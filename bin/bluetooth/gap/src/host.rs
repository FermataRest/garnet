// Copyright 2018 The Fuchsia Authors. All rights reserved.
// Use of this source code is governed by a BSD-style license that can be
// found in the LICENSE file.

use fidl_fuchsia_bluetooth_control::AdapterInfo;
use fidl_fuchsia_bluetooth_host::HostProxy;
//use fidl_fuchsia_bluetooth_control::PairingDelegateMarker;
//use fidl_fuchsia_bluetooth_control::{InputCapabilityType, OutputCapabilityType};
//use fuchsia_syslog::{fx_log, fx_log_err, fx_log_info};
use std::path::PathBuf;

//use fidl_fuchsia_bluetooth_host::HostEvent::*;

use futures::channel::oneshot;
use futures::channel::oneshot::Receiver;

use crate::types::bt;
use crate::types::*;

/// Type representing a BT Adapter with a loaded Host Device Driver
pub struct FidlHost {
    device_path: PathBuf,
    proxy: HostProxy,
    info: AdapterInfo,
}

/*
impl FidlHost {
    // TODO - what is the right API for creation?
    pub async fn open(device_path: PathBuf) -> Result<Self> {}

    pub fn path(&self) -> &Path { &self.device_path }

    pub fn get_info(&self) -> &AdapterInfo { &self.info }

    pub async fn start_discovery(&mut self) -> bt::Result<()> {
        self.proxy.start_discovery()
    }
    pub async fn stop_discovery(&self) -> bt::Result<()> {
        self.proxy.stop_discovery()
    }

    pub fn set_host_pairing_delegate(
        &self,
        input: InputCapabilityType,
        output: OutputCapabilityType,
        delegate: ClientEnd<PairingDelegateMarker>
    ) {
        self.proxy.set_pairing_delegate(input, output, Some(delegate));
    }

    pub fn connect(remote_device: DeviceId) {
        self.proxy.connect(remote_device)
    }
    pub fn disconnect(remote_device: DeviceId) {
        self.proxy.disconnect(remote_device)
    }

    pub async fn set_name(&self, mut name: String) -> bt::Result<()> {
        self.proxy.set_local_name(&mut name)
    }

    pub fn close(&self) -> bt::Result<()> {
        self.proxy.close()
    }

    pub async fn restore_bonds(&self, mut bonds: Vec<BondingData>) -> bt::Result<()> {
        self.proxy.add_bonded_devices(&mut bonds.iter_mut())
    }

    pub async fn set_connectable(&self, value: bool) -> bt::Result<()> {
        self.proxy.set_connectable(value)
    }

    pub async fn set_discoverable(&self, discoverable: bool) -> bt::Result<()> {
        self.proxy.set_discoverable(discoverable)
    }

    pub fn enable_background_scan(&self, enable: bool) -> bt::Result<()> {
        self.proxy.enable_background_scan(enable)
    }
}
    */

/*
// TODO - This should perhaps be processed at the dispatcher level? Only the first requires
// modifying the Host, and that could be done by the dispatcher?
// TODO - OR, we could just forward everything that isn't an AdapterStateChanged?
pub async fn run_host(&mut self, event: HostEvent, dispatcher: HostDispatcher) -> fidl::Result<()> {
    match event {
        // On adapter state changes, we want to update our internal state
        OnAdapterStateChanged{ state } => {
            self.info.state = Some(Box::new(clone_host_state(&state)));
        }
        // On everything else, we forward to the dispatcher?
        OnDeviceUpdated{ device } => dispatcher.on_device_updated(device),
        OnDeviceRemoved{ identifier } => dispatcher.on_device_removed(identifier),
        OnNewBondingData{ data } => 
            if let Err(e) = dispatcher.store_bond(data) {
                fx_log_err!("Failed to persist bonding data: {:#?}", e);
            }
    };
}
*/

/*
trait HostLike {
    pub fn set_host_pairing_delegate( &self,
        input: InputCapabilityType, output: OutputCapabilityType,
        delegate: ClientEnd<PairingDelegateMarker>
    );

    pub fn get_info(&self) -> &AdapterInfo;

    pub fn start_discovery(&mut self) -> Receiver<bt::Result<()>>;
    pub fn stop_discovery(&self) -> Receiver<bt::Result<()>>;

    pub fn connect(remote_device: DeviceId);
    pub fn disconnect(remote_device: DeviceId);

    pub fn set_name(&self, mut name: String) -> Receiver<bt::Result<()>>;
    pub fn close(&self) -> bt::Result<()>;
    pub fn restore_bonds(&self, mut bonds: Vec<BondingData>) -> Receiver<bt::Result<()>>;
    pub fn set_connectable(&self, value: bool) -> Receiver<bt::Result<()>>;

    pub fn set_discoverable(&self, discoverable: bool) -> Receiver<bt::Result<()>>;
    pub fn enable_background_scan(&self, enable: bool) -> bt::Result<()>;
}
*/

trait Connectable {
    fn connect(remote_device: DeviceId);
    fn disconnect(remote_device: DeviceId);
}

pub trait Discovery {
    fn start_discovery(&mut self) -> Receiver<bt::Result<()>>;
    fn stop_discovery(&self) -> Receiver<bt::Result<()>>;
}

pub trait Host : Discovery {
}

impl Discovery for FidlHost {
    fn start_discovery(&mut self) -> Receiver<bt::Result<()>> {
        let (_, receiver) = oneshot::channel();
        receiver
    }
    fn stop_discovery(&self) -> Receiver<bt::Result<()>> {
        let (_, receiver) = oneshot::channel();
        receiver
    }
}

impl Host for FidlHost {}


#[cfg(test)]
mod Fake {
    /// A Fake Host for unit testing
    pub struct Host {}

    impl Host {
        pub fn new() -> Host { Host {} }
    }
}

#[cfg(test)]
impl Discovery for Fake::Host {
    fn start_discovery(&mut self) -> Receiver<bt::Result<()>> {
        let (sender,receiver) = oneshot::channel::<bt::Result<()>>();
        let _ = sender.send(Ok(()));
        receiver
    }
    fn stop_discovery(&self) -> Receiver<bt::Result<()>> {
        let (sender,receiver) = oneshot::channel::<bt::Result<()>>();
        let _ = sender.send(Ok(()));
        receiver
    }
}

#[cfg(test)]
impl Host for Fake::Host {
}
