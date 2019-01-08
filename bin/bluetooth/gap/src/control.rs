// Copyright 2018 The Fuchsia Authors. All rights reserved.
// Use of this source code is governed by a BSD-style license that can be
// found in the LICENSE file.

use crate::host_dispatcher::*;
use failure::Error;
use fidl::endpoints::RequestStream;
//use fidl_fuchsia_bluetooth;
use fidl_fuchsia_bluetooth_control::{ControlRequest, ControlRequestStream};
use fuchsia_async as fasync;
//use fuchsia_bluetooth::bt_fidl_status;
use futures::prelude::*;

use crate::actor::ActorHandle;
use crate::host::Host;

//struct ControlSession {
    //discovery_token: Option<Arc<DiscoveryRequestToken>>,
    //discoverable_token: Option<Arc<DiscoverableRequestToken>>
//}

//impl ControlSession {
    //fn new() -> ControlSession {
        //ControlSession { discovery_token: None, discoverable_token: None }
    //}
//}

pub async fn control_service<H: Host>(d: ActorHandle<HostDispatcherMsg<H>>, chan: fasync::Channel) -> Result<(), Error> {
    let mut stream = ControlRequestStream::from_channel(chan);
    //let event_listener = Arc::new(stream.control_handle());
    //hd.add_event_listener(Arc::downgrade(&event_listener));
    //let mut session = ControlSession::new();

    while let Some(event) = await!(stream.next()) {
        await!(handler(d.clone(), event?))?;
    }
    Ok(())
}

//fn as_host_dispatcher_msg(event: ControlRequest) -> HostDispatcherMsg {
//}

async fn handler<H: Host>(mut d: ActorHandle<HostDispatcherMsg<H>>, event: ControlRequest) -> fidl::Result<()> {
    match event {
        ControlRequest::RequestDiscovery { discovery, .. } => {
            if discovery {
                // TODO d.send(HostDispatcherMsg::StartDiscovery());
                d.send(HostDispatcherMsg::StartDiscovery);
            } else {
                d.send(HostDispatcherMsg::StopDiscovery);
            }

            Ok(())
        }
        _ => Ok(())
    }
}
