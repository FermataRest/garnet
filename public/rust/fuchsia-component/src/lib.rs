// Copyright 2017 The Fuchsia Authors. All rights reserved.
// Use of this source code is governed by a BSD-style license that can be
// found in the LICENSE file.

//! Connect to or provide Fuchsia services.

#![feature(futures_api)]

#![deny(warnings)]
#![deny(missing_docs)]

#[allow(unused)] // Remove pending fix to rust-lang/rust#53682
use {
    failure::{Error, ResultExt, Fail, format_err},
    fdio::fdio_sys,
    fuchsia_async as fasync,
    futures::{
        Stream, Poll,
        stream::{FuturesUnordered, StreamExt, StreamFuture},
        task::LocalWaker,
    },
    fidl::endpoints::{RequestStream, ServiceMarker, Proxy},
    fidl_fuchsia_io::{
        DirectoryRequestStream,
        DirectoryRequest,
        DirectoryObject,
        NodeAttributes,
        NodeInfo,
    },
    fidl_fuchsia_sys::{
        ComponentControllerProxy,
        EnvironmentControllerProxy,
        EnvironmentMarker,
        EnvironmentOptions,
        FlatNamespace,
        LauncherMarker,
        LauncherProxy,
        LaunchInfo,
        LoaderMarker,
        ServiceList,
    },
    fuchsia_zircon::{self as zx, Peered, Signals},
    pin_utils::{unsafe_pinned, unsafe_unpinned},
    std::{
        fs::File,
        marker::{PhantomData, Unpin},
        os::unix::io::IntoRawFd,
        pin::Pin,
    },
};

#[macro_export]
macro_rules! fuchsia_single_component_package_url {
    ($component_name:expr) => {
        concat!(
            "fuchsia-pkg://fuchsia.com/",
            $component_name,
            "#meta/",
            $component_name,
            ".cmx",
            )
    }
}

/// Tools for starting or connecting to existing Fuchsia applications and services.
pub mod client {
    use super::*;

    /// Connect to a FIDL service using the provided channel and namespace prefix.
    pub fn connect_channel_to_service_at<S: ServiceMarker>(
        server_end: zx::Channel,
        service_prefix: &str,
    ) -> Result<(), Error> {
        let service_path = format!("{}/{}", service_prefix, S::NAME);
        fdio::service_connect(&service_path, server_end)
            .with_context(|_| format!("Error connecting to service path: {}", service_path))?;
        Ok(())
    }

    /// Connect to a FIDL service using the provided channel.
    pub fn connect_channel_to_service<S: ServiceMarker>(server_end: zx::Channel)
        -> Result<(), Error>
    {
        connect_channel_to_service_at::<S>(server_end, "/svc")
    }

    /// Connect to a FIDL service using the provided namespace prefix.
    pub fn connect_to_service_at<S: ServiceMarker>(service_prefix: &str)
        -> Result<S::Proxy, Error>
    {
        let (proxy, server) = zx::Channel::create()?;
        connect_channel_to_service_at::<S>(server, service_prefix)?;
        let proxy = fasync::Channel::from_channel(proxy)?;
        Ok(S::Proxy::from_channel(proxy))
    }

    /// Connect to a FIDL service using the application root namespace.
    pub fn connect_to_service<S: ServiceMarker>()
        -> Result<S::Proxy, Error>
    {
        connect_to_service_at::<S>("/svc")
    }

    /// Adds a new directory to the namespace for the new process.
    pub fn add_dir_to_namespace(namespace: &mut FlatNamespace, path: String, dir: File) -> Result<(), Error> {
        let (mut channels, _) = fdio::transfer_fd(dir)?;
        if channels.len() != 1 {
            return Err(format_err!("fdio_transfer_fd() returned unexpected number of handles"));
        }

        namespace.paths.push(path);
        namespace.directories.push(channels.remove(0));

        Ok(())
    }

    /// Returns a connection to the application launcher service.
    pub fn launcher() -> Result<LauncherProxy, Error> {
        connect_to_service::<LauncherMarker>()
    }

    /// Launch an application at the specified URL.
    pub fn launch(
        launcher: &LauncherProxy,
        url: String,
        arguments: Option<Vec<String>>,
    ) -> Result<App, Error> {
        let (controller, controller_server_end) = zx::Channel::create()?;
        let (directory_request, directory_server_chan) = zx::Channel::create()?;

        let mut launch_info = LaunchInfo {
            url,
            arguments,
            out: None,
            err: None,
            directory_request: Some(directory_server_chan),
            flat_namespace: None,
            additional_services: None,
        };

        launcher
            .create_component(&mut launch_info, Some(controller_server_end.into()))
            .context("Failed to start a new Fuchsia application.")?;

        let controller = fasync::Channel::from_channel(controller)?;
        let controller = ComponentControllerProxy::new(controller);

        Ok(App { directory_request, controller })
    }

    /// `App` represents a launched application.
    ///
    /// When `App` is dropped, launched application will be terminated.
    #[must_use = "Dropping `App` will cause the application to be terminated."]
    pub struct App {
        // directory_request is a directory protocol channel
        directory_request: zx::Channel,

        // Keeps the component alive until `App` is dropped.
        controller: ComponentControllerProxy,
    }

    impl App {
        /// Returns a reference to the directory protocol channel of the application.
        #[inline]
        pub fn directory_channel(&self) -> &zx::Channel {
            &self.directory_request
        }

        /// Returns a reference to the component controller.
        #[inline]
        pub fn controller(&self) -> &ComponentControllerProxy {
            &self.controller
        }

        /// Connect to a service provided by the `App`.
        #[inline]
        pub fn connect_to_service<S: ServiceMarker>(&self, service: S)
            -> Result<S::Proxy, Error>
        {
            let (client_channel, server_channel) = zx::Channel::create()?;
            self.pass_to_service(service, server_channel)?;
            Ok(S::Proxy::from_channel(fasync::Channel::from_channel(client_channel)?))
        }

        /// Connect to a service by passing a channel for the server.
        #[inline]
        pub fn pass_to_service<S: ServiceMarker>(&self, _: S, server_channel: zx::Channel)
            -> Result<(), Error>
        {
            self.pass_to_named_service(S::NAME, server_channel)
        }

        /// Connect to a service by name.
        #[inline]
        pub fn pass_to_named_service(&self, service_name: &str, server_channel: zx::Channel)
            -> Result<(), Error>
        {
            fdio::service_connect_at(&self.directory_request, service_name, server_channel)?;
            Ok(())
        }
    }
}

/// Tools for providing Fuchsia services.
pub mod server {
    use super::*;

    /// Startup handle types, derived from zircon/system/public/zircon/processargs.h.
    /// Other variants may be added in the future.
    #[repr(u32)]
    enum HandleType {
        /// Server endpoint for handling connections to appmgr services.
        DirectoryRequest = 0x3B,
    }

    fn take_startup_handle(htype: HandleType) -> Option<zx::Handle> {
        unsafe {
            let raw = zx_take_startup_handle(htype as u32);
            if raw == zx::sys::ZX_HANDLE_INVALID {
                None
            } else {
                Some(zx::Handle::from_raw(raw))
            }
        }
    }

    extern {
        fn zx_take_startup_handle(id: u32) -> zx::sys::zx_handle_t;
    }

    /// An error indicating the directory startup handle was already taken
    #[derive(Debug, Fail)]
    #[fail(display = "The startup handle on which the FIDL server attempted to start was missing.")]
    pub struct MissingStartupHandle;

    /// Take the process PA_DIRECTORY_REQUEST channel.
    ///
    /// This function will fail if called multiple times in one process,
    /// or if it is called from a process without a directory request channel.
    pub fn take_directory_request_handle() -> Result<zx::Channel, MissingStartupHandle> {
        take_startup_handle(HandleType::DirectoryRequest)
            .map(zx::Channel::from)
            .ok_or(MissingStartupHandle)
    }

    /// Create a service connect stream over which to provide services by
    /// taking the directory request handle.
    ///
    /// This function will fail if called multiple times in one process,
    /// or if it is called from a process without a directory request channel.
    pub fn take_service_connect_stream() -> Result<ServiceConnectStream, Error> {
        let async_chan = fasync::Channel::from_channel(take_directory_request_handle()?)?;
        Ok(ServiceConnectStream::from_channel(async_chan))
    }

    /// An object that can connect service request (String, zx::Channel) pairs
    /// to an appropriate service.
    pub trait ServiceProvider {
        /// Whether or not the given `ServiceProvider` can connect requests
        /// to a service with the name `service_name`.
        fn can_serve(&self, service_name: &str) -> bool;

        /// Provide a service with the identifier `service_name` to `channel`.
        ///
        /// Callers must first ensure that this `ServiceProvider` can serve
        /// requests with this `service_name` by calling `can_serve`.
        fn serve(&mut self, service_name: String, channel: zx::Channel);
    }

    /// A `ServiceProvider` implementation created with `service_provider_fn`.
    pub struct ServiceProviderFn<F, Marker>(F, PhantomData<Marker>);

    impl<F, Marker> ServiceProvider for ServiceProviderFn<F, Marker>
    where
        F: FnMut(Marker::RequestStream),
        Marker: ServiceMarker,
    {
        fn can_serve(&self, service_name: &str) -> bool {
            service_name == Marker::NAME
        }

        fn serve(&mut self, service_name: String, channel: zx::Channel) {
            debug_assert!(service_name == Marker::NAME);
            match fasync::Channel::from_channel(channel) {
                Ok(chan) => (self.0)(Marker::RequestStream::from_channel(chan)),
                Err(e) => eprintln!("Unable to create fasync::Channel: {:?}", e),
            }
        }
    }

    /// Create an implementation of `ServiceProviderFn` using a function or closure.
    pub fn service_provider_fn<F, Marker>(f: F) -> ServiceProviderFn<F, Marker>
    where
        F: FnMut(Marker::RequestStream),
        Marker: ServiceMarker,
    {
        ServiceProviderFn(f, PhantomData)
    }

    /// A combinator created by `add_service` which adds a service provider to handle
    /// incoming requests from a service connect stream. Requests to the service provided
    /// by `service_provider` will be filtered out of the stream and served using
    /// the `service_provider`.
    pub struct WithProvider<St, Sp> {
        stream: St,
        service_provider: Sp,
    }

    impl<St: Unpin, Sp> Unpin for WithProvider<St, Sp> {}

    impl<St, Sp> WithProvider<St, Sp>
    where
        St: Stream<Item = (String, zx::Channel)>,
        Sp: ServiceProvider,
    {
        // Safety: `WithProvider` can safely project pinning to `stream` because
        // it implements `Unpin` iff `stream` implements `Unpin`.
        // `service_provider` is not accessed in a pinned manner.
        unsafe_pinned!(stream: St);
        unsafe_unpinned!(service_provider: Sp);
    }

    impl<St, Sp> Stream for WithProvider<St, Sp>
    where
        St: Stream<Item = (String, zx::Channel)>,
        Sp: ServiceProvider,
    {
        type Item = (String, zx::Channel);
        fn poll_next(mut self: Pin<&mut Self>, lw: &LocalWaker) -> Poll<Option<Self::Item>> {
            loop {
                match self.as_mut().stream().poll_next(lw) {
                    Poll::Ready(Some((name, chan))) => {
                        let sp = self.as_mut().service_provider();
                        if sp.can_serve(&*name) {
                            sp.serve(name, chan);
                        } else {
                            return Poll::Ready(Some((name, chan)))
                        }
                    }
                    x => return x,
                }
            }
        }
    }

    /// An extension trait for `Stream`s of `(String, zx::Channel)`
    /// connection requests.
    pub trait ServiceConnectStreamExt: Stream<Item = (String, zx::Channel)> + Sized {
        /// Adds a service provider to handle the stream. Requests to the service provided
        /// by `service_provider` will be filtered out of the stream and served using
        /// `service_provider`.
        fn add_service<Sp: ServiceProvider>(self, service_provider: Sp)
            -> WithProvider<Self, Sp>
        {
            WithProvider {
                stream: self,
                service_provider,
            }
        }

        /// Add a service that proxies requests to the current environment.
        fn add_proxy_service<S: ServiceMarker>(self) -> WithProvider<Self, ProxyService<S>> {
            self.add_service(ProxyService(PhantomData))
        }

        /// Add a service that proxies requests to a lazily-launched component.
        ///
        /// Note: the launched component will only live for as long as the resulting stream.
        fn add_component_proxy_service<S: ServiceMarker>(
            self,
            component_url: String,
            args: Option<Vec<String>>,
        ) -> WithProvider<Self, ComponentProxyService<S>> {
            self.add_service(ComponentProxyService {
                app_or_args: AppOrArgs::Args {
                    component_url,
                    args,
                },
                marker: PhantomData,
            })
        }
    }

    impl<St> ServiceConnectStreamExt for St
    where
        St: Stream<Item = (String, zx::Channel)> + Sized
    {}

    /// A service which directly proxies requests to the outer environment.
    pub struct ProxyService<S>(PhantomData<S>);

    impl<S: ServiceMarker> ServiceProvider for ProxyService<S> {
        fn can_serve(&self, service_name: &str) -> bool {
            service_name == S::NAME
        }

        fn serve(&mut self, service_name: String, chan: zx::Channel) {
            debug_assert!(service_name == S::NAME);
            if let Err(e) = crate::client::connect_channel_to_service::<S>(chan) {
                eprintln!("failed to proxy requests to {}: {:?}", S::NAME, e);
            }
        }
    }

    enum AppOrArgs {
        Args {
            component_url: String,
            args: Option<Vec<String>>,
        },
        App(crate::client::App),
        FailedLaunch,
    }

    /// A service which directly proxies requests to a lazily-launched component.
    pub struct ComponentProxyService<S> {
        app_or_args: AppOrArgs,
        marker: PhantomData<S>,
    }

    impl<S: ServiceMarker> ServiceProvider for ComponentProxyService<S> {
        fn can_serve(&self, service_name: &str) -> bool {
            service_name == S::NAME
        }

        fn serve(&mut self, service_name: String, chan: zx::Channel) {
            debug_assert!(service_name == S::NAME);
            let app = match std::mem::replace(&mut self.app_or_args, AppOrArgs::FailedLaunch) {
                AppOrArgs::Args { component_url, args } => {
                    let res = (|| crate::client::launch(
                        &crate::client::launcher()?,
                        component_url,
                        args,
                    ))();
                    match res {
                        Ok(app) => app,
                        Err(e) => {
                            eprintln!("ComponentProxyService failed to launch component: {:?}", e);
                            return
                        }
                    }
                }
                AppOrArgs::App(app) => app,
                AppOrArgs::FailedLaunch => return,
            };
            if let Err(e) = app.pass_to_named_service(&*service_name, chan) {
                eprintln!("ComponentProxyService failed to pass along channel: {:?}", e);
            }
            self.app_or_args = AppOrArgs::App(app);
        }
    }

    /*
    /// Start serving directory protocol service requests via a `ServiceList`.
    /// The resulting `ServiceList` can be attached to a new environment in
    /// order to provide child components with access to these services.
    pub fn start_services_list(self) -> Result<(FdioServer, ServiceList), Error> {
        let (chan1, chan2) = zx::Channel::create()?;

        self.start_on_channel(chan1).map(|fdio_server| {
            let names = fdio_server.factories
                            .iter()
                            .map(|x| x.service_name().to_owned())
                            .collect();
            (
                fdio_server,
                ServiceList {
                    names,
                    provider: None,
                    host_directory: Some(chan2),
                },
            )
        })
    }

    /// Starts a new component inside an environment that only has access to
    /// the services provided through this `ServicesServer`.
    ///
    /// Note that the resulting `App` and `EnvironmentControllerProxy` must be kept
    /// alive for the component to continue running. Once they are dropped, the
    /// component will be destroyed.
    pub fn launch_component_in_nested_environment(
        self,
        url: String,
        arguments: Option<Vec<String>>,
        environment_label: &str,
    ) -> Result<(FdioServer, EnvironmentControllerProxy, crate::client::App), Error> {
        let env = crate::client::connect_to_service::<EnvironmentMarker>()
            .context("connecting to current environment")?;
        let services_with_loader = self.add_proxy_service::<LoaderMarker>();
        let (fdio_server, mut service_list) = services_with_loader.start_services_list()?;

        let (new_env, new_env_server_end) = fidl::endpoints::create_proxy()?;
        let (new_env_controller, new_env_controller_server_end) = fidl::endpoints::create_proxy()?;
        env.create_nested_environment(
            new_env_server_end,
            Some(new_env_controller_server_end),
            Some(environment_label),
            Some(fidl::encoding::OutOfLine(&mut service_list)),
            &mut EnvironmentOptions {
                inherit_parent_services: false,
                allow_parent_runners: false,
                kill_on_oom: false,
            },
        ).context("creating isolated environment")?;

        let (launcher_proxy, launcher_server_end) = fidl::endpoints::create_proxy()?;
        new_env.get_launcher(launcher_server_end)
            .context("getting nested environment launcher")?;

        let app = crate::client::launch(&launcher_proxy, url, arguments)?;
        Ok((fdio_server, new_env_controller, app))
    }
    */

    /// `ServiceConnectStream` is a stream of service connect requests.
    ///
    /// Internally, it acts as a very basic vfs directory server that only
    /// responds to  OPEN and CLONE messages. OPEN requests cause the stream
    /// to yield a (service_name, channel) pair.
    #[must_use = "futures must be polled"]
    pub struct ServiceConnectStream {
        // The open connections to this FDIO server. These connections
        // represent external clients who may attempt to open services.
        connections: FuturesUnordered<StreamFuture<DirectoryRequestStream>>,
    }

    impl Unpin for ServiceConnectStream {}

    impl ServiceConnectStream {
        /// Create a new `ServiceConnectStream`.
        ///
        /// In order for this stream to yield any elements, it will first have to be given
        /// channels to serve.
        pub fn new() -> Self {
            ServiceConnectStream { connections: FuturesUnordered::new() }
        }

        /// Create a new `ServiceConnectStream` from a channel on which to provide services.
        pub fn from_channel(chan: fasync::Channel) -> Self {
            let mut this = Self::new();
            this.serve_channel(chan);
            this
        }

        /// Add an additional connection to provide services to.
        pub fn serve_channel(&mut self, chan: fasync::Channel) -> &mut Self {
            self.connections.push(DirectoryRequestStream::from_channel(chan).into_future());
            self
        }

        fn handle_request(&mut self, req: DirectoryRequest) -> Result<Option<(String, zx::Channel)>, Error> {
            match req {
                DirectoryRequest::Clone { object, .. } => {
                    let service_channel = fasync::Channel::from_channel(object.into_channel())?;
                    self.serve_channel(service_channel);
                }
                DirectoryRequest::Close { responder, } => responder.send(zx::sys::ZX_OK)?,
                DirectoryRequest::Open { path, object, .. } => {
                    // This mechanism to open "public" redirects the service
                    // request to the FDIO Server itself for historical reasons.
                    //
                    // This has the unfortunate implication that "public" can be
                    // continually opened from the directory, resulting in paths
                    // like "public/public/public".
                    //
                    // TODO(smklein): Implement a more realistic pseudo-directory,
                    // capable of distinguishing between different characteristics
                    // of imported / exported directories.
                    let channel = object.into_channel();
                    if path == "public" {
                        let service_channel = fasync::Channel::from_channel(channel)?;
                        self.serve_channel(service_channel);
                    } else {
                        return Ok(Some((path, channel)));
                    }
                }
                DirectoryRequest::Describe { responder, .. } => {
                    let mut info = NodeInfo::Directory(DirectoryObject { reserved: 0 } );
                    responder.send(&mut info)?;
                }
                // Unsupported / Ignored methods.
                DirectoryRequest::GetAttr { responder, } => {
                    let mut attrs = NodeAttributes {
                        mode: 0,
                        id: 0,
                        content_size: 0,
                        storage_size: 0,
                        link_count: 0,
                        creation_time: 0,
                        modification_time: 0,
                    };
                    responder.send(zx::sys::ZX_ERR_NOT_SUPPORTED, &mut attrs)?;
                }
                DirectoryRequest::SetAttr { responder, .. } => responder.send(zx::sys::ZX_ERR_NOT_SUPPORTED)?,
                DirectoryRequest::Ioctl { responder, .. } => {
                    responder.send(zx::sys::ZX_ERR_NOT_SUPPORTED,
                                   &mut std::iter::empty(),
                                   &mut std::iter::empty())?
                }
                DirectoryRequest::Sync { responder, } => responder.send(zx::sys::ZX_ERR_NOT_SUPPORTED)?,
                DirectoryRequest::Unlink { responder, .. } => responder.send(zx::sys::ZX_ERR_NOT_SUPPORTED)?,
                DirectoryRequest::ReadDirents { responder, .. } => responder.send(zx::sys::ZX_ERR_NOT_SUPPORTED, &mut std::iter::empty())?,
                DirectoryRequest::Rewind { responder, } => responder.send(zx::sys::ZX_ERR_NOT_SUPPORTED)?,
                DirectoryRequest::GetToken { responder, } => responder.send(zx::sys::ZX_ERR_NOT_SUPPORTED, None)?,
                DirectoryRequest::Rename { responder, .. } => responder.send(zx::sys::ZX_ERR_NOT_SUPPORTED)?,
                DirectoryRequest::Link { responder, .. } => responder.send(zx::sys::ZX_ERR_NOT_SUPPORTED)?,
                DirectoryRequest::Watch { responder, .. } => responder.send(zx::sys::ZX_ERR_NOT_SUPPORTED)?,
            }
            Ok(None)
        }
    }

    impl Stream for ServiceConnectStream {
        type Item = (String, zx::Channel);

        fn poll_next(mut self: Pin<&mut Self>, lw: &LocalWaker) -> Poll<Option<Self::Item>> {
            loop {
                let (maybe_request, stream) = match self.connections.poll_next_unpin(lw) {
                    Poll::Ready(Some(r)) => r,
                    Poll::Ready(None) => return Poll::Ready(None),
                    Poll::Pending => return Poll::Pending,
                };
                if let Some(Ok(request)) = maybe_request {
                    if let Ok(opt) = self.handle_request(request) {
                        self.connections.push(stream.into_future());
                        if let Some(r) = opt {
                            return Poll::Ready(Some(r));
                        }
                    }
                }
            }
        }
    }
}
