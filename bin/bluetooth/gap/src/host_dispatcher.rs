// Copyright 2019 The Fuchsia Authors. All rights reserved.
// Use of this source code is governed by a BSD-style license that can be
// found in the LICENSE file.

use {
    fidl_fuchsia_bluetooth_control::ControlRequest,
    fidl_fuchsia_bluetooth_host::HostEvent,
    fuchsia_syslog::fx_log_warn,
    std::collections::{HashMap, HashSet},
    std::path::{Path, PathBuf},
    uuid::Uuid,
};

use crate::{
    actor::{Actor, ActorHandle, ActorContext},
    adapters::AdapterEvent::*,
    host::Host,
    types::{*, DiscoveryState::*},
    discovery::*
};

/// --- THE NEW BT-GAP ---

/// The HostDispatcher acts as a proxy aggregating multiple Hosts
/// It appears as a Host to higher level systems, and is responsible for
/// routing commands to the appropriate Host

pub struct HostDispatcher<H: Host> {
    /// Bluetooth Hosts under management
    hosts: HashMap<HostId, H>,

    /// Currently 'active' host
    active_host: Option<HostId>,

    /// Discovery
    discovery:          DiscoveryState,
    discovery_sessions: HashSet<Uuid>,
}

impl<H: Host> HostDispatcher<H> {
    pub fn new() -> HostDispatcher<H> {
        HostDispatcher {
            hosts: HashMap::new(),
            active_host: None,
            discovery: NotDiscovering,
            discovery_sessions: HashSet::new(),
        }
    }

    fn add_host(&mut self, id: HostId, host: H) {
        self.hosts.insert(id, host);
        // TODO - update states, e.g. discovery?
    }

    fn rm_host(&mut self, to_be_removed: &Path) {
        // only keep ones != our path, i.e. remove if it has our path
        self.hosts.retain(|_,h| h.path() != to_be_removed);
        // TODO - update states, e.g. discovery?
    }

    // TODO
    // We could just wait for a DiscoveryStarted message
    // What does the control fidl service method looks like?
    // They need to wait for a response - perhaps register a listener?
    pub fn start_discovery(&mut self, handle: ActorHandle<HostDispatcherMsg<H>>) -> bt::Result<DiscoverySession> {
        if !self.hosts.is_empty() {
            let session = DiscoverySession::new( handle.contramap(|CloseDiscoverySession{ session_id }| { HostDispatcherMsg::StopDiscovery(session_id) } ));
            self.discovery_sessions.insert( session.session_id );
            if self.discovery == NotDiscovering {
                self.enable_discovery()
            }
            Ok(session)
        } else {
            Err(bt::Error::NoAdapter)
        }
    }

    fn enable_discovery(&mut self) {
        // TODO - this should probably fail if *all* hosts fail to start_discovery
        // as long as one succeeds, report success
        // TODO - use the result
        for (_,host) in self.hosts.iter_mut() { let _r = host.start_discovery(); }
        self.discovery = Discovering;
    }

    fn disable_discovery(&mut self) {
        // TODO - use the result
        for (_,host) in self.hosts.iter_mut() { let _r = host.stop_discovery(); }
        self.discovery = NotDiscovering;
    }

    fn stop_discovery(&mut self, session_id: Uuid) {
        let existed = self.discovery_sessions.remove(&session_id);
        if !existed {
            fx_log_warn!("Tried to close a non-existent discovery session")
        }
        if self.discovery == Discovering && self.discovery_sessions.is_empty() {
            self.disable_discovery()
        }
    }

    fn activate_host(&mut self, id: HostId) -> Result<(), ()> {
        if self.active_host.as_ref() == Some(&id) {
            // It's already active; no-op
            return Ok(())
        }
        if let Some(_host) = self.hosts.get(&id) {
            // Activate `id`
            self.active_host = Some(id);
            // TODO - enable activated state
            //
            // // Initialize bt-gap as this host's pairing delegate.
            // start_pairing_delegate(self.clone(), host.clone())?;
            // // TODO(NET-1445): Only the active host should be made connectable and scanning in the background.
            // await!(host.set_connectable(true)).map_err(|_| err_msg("failed to set connectable"))?;
            // host.enable_background_scan(true).map_err(|_| err_msg("failed to enable background scan"))?;
            Ok(())
        } else {
            fx_log_warn!("Cannot activate host {}, it does not exist", id);
            Err(())
        }
    }
}

pub enum HostDispatcherMsg<H> {
    StartDiscovery(ActorHandle<bt::Result<DiscoverySession>>),
    StopDiscovery(Uuid),
    AdapterAdded(HostId, H),
    AdapterRemoved(PathBuf),
    HostMsg(HostEvent),
    ControlMsg(ControlRequest),
}

impl<H: Host + Send + Sync> Actor for HostDispatcher<H> {
    type Message = HostDispatcherMsg<H>;

    fn update(&mut self, msg: Self::Message, _cx: ActorContext<HostDispatcher<H>>) {
        match msg {
            HostDispatcherMsg::StartDiscovery(mut sender) => {
                let session = self.start_discovery(_cx.handle);
                let _todo = sender.send(session);
            }
            HostDispatcherMsg::StopDiscovery(session_id) => {
                self.stop_discovery(session_id);
            }
            HostDispatcherMsg::HostMsg(_) => panic!("NYI"),
            HostDispatcherMsg::AdapterAdded(id, host) => self.add_host(id, host),
            HostDispatcherMsg::AdapterRemoved(path) => self.rm_host(&path),
            HostDispatcherMsg::ControlMsg(ControlRequest::RequestDiscovery{ .. }) => panic!("NYI"),
            HostDispatcherMsg::ControlMsg(_) => panic!("NYI"),
        }
    }
}

#[cfg(test)]
mod test {
    use futures::channel::mpsc;
    use crate::host_dispatcher::*;
    use crate::host::fake;

    #[test]
    fn test_discovery() {
        let mut dispatcher = HostDispatcher::<fake::Host>::new();
        dispatcher.add_host(HostId::from("fakehost"), fake::Host::new());

        let (sender, _receiver) = mpsc::unbounded::<HostDispatcherMsg<fake::Host>>();
        let handle = ActorHandle::Channel(sender);
        {
            let _discovery_will_be_dropped = dispatcher.start_discovery(handle);
            assert!(dispatcher.discovery == Discovering);
            // Drop::drop(discovery);
        }
        // assert that _receiver received the termination?
        assert!(dispatcher.discovery == NotDiscovering);
    }

    #[test]
    fn test_discovery_2() {
        let mut executor = fasync::Executor::new().context("Error creating executor")?;
        let mut system = System::new();
        let dispatcher = HostDispatcher::<fake::Host>::new();
        dispatcher.add_host(HostId::from("fakehost"), fake::Host::new());
        let dispatcher = system.spawn(dispatcher);
        let run = system.run(executor.ehandle());

        {
            let _discovery_will_be_dropped = dispatcher.send(StartDiscovery);
            let result = await!(ask(&mut system, &mut dispatcher, |h| HostDispatcherMsg::StartDiscovery(h)));
            let result = executor.run(result);
            // assert(fake_host.discovery == Discovering)
        }
        executor.run_until_stalled(run);
        // assert(fake_host.discovery == NotDiscovering)
        assert!(dispatcher.discovery == NotDiscovering);
    }

    /*
    #[test]
    fn test_multi_discovery() {
        let dispatcher = HostDispatcher::new();
        dispatcher.add_host(Host::fake());
        let discoveries = [1..3].map(|_| dispatcher.start_discovery());
        let (head, tail) = discoveries.randomize().split_at(1);
        for d in tail {
            Drop::drop(d);
            assert!(dispatcher.discovery == Discovering);
        }
        Drop::drop(head);
        assert!(dispatcher.discovery == NotDiscovering);
    }
    */
}
















/*
impl HostDispatcher {
    // Adapter Management
    pub fn hosts(&self) -> Vec<AdapterInfo>;
    pub fn active_adapter(&self) -> Option<AdapterInfo>;
    pub fn set_active_adapter(&mut self, id: HostId) -> bt::Result<()>;

    // Device listing
    pub fn remote_devices(&self) -> Vec<RemoteDevice>;

    // Device Control
    pub async fn connect(&mut self, device_id: String) -> bt::Result<()>;
    pub async fn disconnect(&mut self, device_id: String) -> bt::Result<()>;
    pub async fn forget(&mut self, _device_id: String) -> bt::Result<()>;

    // Adapter Control
    pub async fn set_name(&mut self, name: Option<String>) -> bt::Result<()>;
    pub async fn start_discovery(&mut self) -> bt::Result<DiscoverySession>;
    pub async fn set_discoverable(&mut self) -> DiscoverableRequest;

    // System control
    pub fn subscribe_device_events(&mut self, handle: Weak<ControlControlHandle>); // TODO can we take a channel instead of fidl handle?
    // pub fn subscribe_device_events(&mut self, chan: Channel<RemoteDeviceEvent>);
    pub fn request_host_service(mut self, chan: fasync::Channel, service: HostService);
    pub fn set_pairing_delegate(&mut self, delegate: Option<PairingDelegateProxy>) -> bool;
    pub fn set_io_capability(&mut self, input: InputCapabilityType, output: OutputCapabilityType);

    // Bonding
    pub fn store_bond(&mut self, bond: BondingData) -> Result<(),Error>;
}
*/


/*
/// Set the active adapter for this HostDispatcher
pub fn set_active_adapter(&mut self, id: HostId) -> Result<()> {
    if self.hosts.contains_key(id) {
        let current = self.active_adapter();
        if current != id {
            self.deactivate(current);
        }
        self.activate(id);
        Ok(())
    } else {
        Err(MissingAdapter)
    }
}

/// Used to set the pairing delegate. If there is a prior pairing delegate connected to the
/// host it will fail. It checks if the existing stored connection is closed, and will
/// overwrite it if so.
// TODO - is this the right return type? Perhaps Result instead?
// Should we be returning false if we successfully cleared the delegate?
pub fn set_pairing_delegate(&mut self, delegate: Option<PairingDelegateProxy>) -> bool {
    if self.pairing_delegate.exists(|d| !d.is_closed()) {
        false
    } else {
        self.pairing_delegate = delegate;
        delegate.is_some()
    }
}
*/
