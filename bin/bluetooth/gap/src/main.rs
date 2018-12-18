// Copyright 2018 The Fuchsia Authors. All rights reserved.
// Use of this source code is governed by a BSD-style license that can be
// found in the LICENSE file.

//#![deny(warnings)]
#![feature(
    futures_api,
    pin,
    arbitrary_self_types,
    await_macro,
    async_await
)]

use failure::{Error, ResultExt};
use fuchsia_async as fasync;
use futures::future::FutureExt;
use futures::stream::TryStreamExt;

mod actor;
mod host;
mod host_dispatcher;
mod types;
mod adapters;

use crate::host_dispatcher::*;
use crate::host::*;
use crate::actor::System;
use crate::adapters::watch_hosts;

fn main() -> Result<(), Error> {
    let executor = fasync::Executor::new().context("Error creating executor")?;
    let mut system = System::new();
    let dispatcher = system.spawn(HostDispatcher::<FidlHost>::new());
    let d = dispatcher.clone();
    fasync::spawn(watch_hosts().try_for_each(move |msg| {
        let res = d.unbounded_send(HostDispatcherMsg::AdapterMsg(msg)).map_err(Error::from);
        async { res }
    }).map(|_| ()));
    //let fidl_server = system.spawn(FidlServer::new(dispatcher));

    system.run(executor)

    /*
    let dispatcher = HostDispatcher::new();
    let fidl_server = FidlServer::new(Dispatcher);
    let device_watcher = DeviceWatcher::new(dispatcher);

    Executor::run(dispatcher, fidl_server, device_watcher);
    */
}
