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
use crate::discovery::*;
use crate::host::Host;

struct ControlSession {
    discovery_session: Option<DiscoverySession>,
}

impl ControlSession {
    fn new() -> ControlSession {
        ControlSession { discovery_session: None }
    }
}

pub async fn control_service<H: Host>(d: ActorHandle<HostDispatcherMsg<H>>, chan: fasync::Channel) -> Result<(), Error> {
    let mut stream = ControlRequestStream::from_channel(chan);
    let mut session = ControlSession::new();

    //let event_listener = Arc::new(stream.control_handle());
    //hd.add_event_listener(Arc::downgrade(&event_listener));

    while let Some(event) = await!(stream.next()) {
        await!(handler(&mut session, d.clone(), event?))?;
    }
    Ok(())
}

async fn handler<H: Host>(session: &mut ControlSession, mut _d: ActorHandle<HostDispatcherMsg<H>>, event: ControlRequest) -> fidl::Result<()> {
    match event {
        ControlRequest::RequestDiscovery { discovery, .. } => {
            if discovery {
                // let handle: ActorHandle<bt::Result<DiscoverySession>> = panic!("NYI");
                // d.send(HostDispatcherMsg::StartDiscovery(handle));
            } else {
                let _dropped = session.discovery_session.take();
            }
            Ok(())
        }
        _ => Ok(())
    }
}
