// Copyright 2018 The Fuchsia Authors. All rights reserved.
// Use of this source code is governed by a BSD-style license that can be
// found in the LICENSE file.

use crate::host_dispatcher::HostDispatcher;
use crate::util::clone_host_state;
use fidl_fuchsia_bluetooth_control::AdapterInfo;
use fidl_fuchsia_bluetooth_control::PairingDelegateMarker;
use fidl_fuchsia_bluetooth_control::{InputCapabilityType, OutputCapabilityType};
use fuchsia_syslog::{fx_log, fx_log_err, fx_log_info};
use std::path::PathBuf;

use HostEvent::*;

/// Type representing a BT Adapter with a loaded Host Device Driver
struct Adapter {}
    device_path: PathBuf,
    proxy: HostProxy,
    info: AdapterInfo,
}

impl Adapter {
    // TODO - what is the right API for creation?
    pub async fn open(device_path: PathBuf) -> Result<Self> {}

    pub fn path(&self) -> &Path { &self.device_path }

    pub fn set_host_pairing_delegate(
        &self,
        input: InputCapabilityType,
        output: OutputCapabilityType,
        delegate: ClientEnd<PairingDelegateMarker>
    ) {
        self.host.set_pairing_delegate(input, output, Some(delegate));
    }

    pub fn get_info(&self) -> &AdapterInfo { &self.info }

    pub fn connect(remote_device: DeviceId) {
        self.host.connect(remote_device)
    }
    pub fn disconnect(remote_device: DeviceId) {
        self.host.disconnect(remote_device)
    }

    pub async fn set_name(&self, mut name: String) -> bt::Result<()> {
        self.host.set_local_name(&mut name)
    }

    pub async fn start_discovery(&mut self) -> bt::Result<()> {
        self.host.start_discovery()
    }

    pub fn close(&self) -> bt::Result<()> {
        self.host.close()
    }

    pub async fn restore_bonds(&self, mut bonds: Vec<BondingData>) -> bt::Result<()> {
        self.host.add_bonded_devices(&mut bonds.iter_mut())
    }

    pub async fn set_connectable(&self, value: bool) -> bt::Result<()> {
        self.host.set_connectable(value)
    }

    pub async fn stop_discovery(&self) -> fidl::Result<Status> {
        self.host.stop_discovery()
    }

    pub fn set_discoverable(&self, discoverable: bool) -> impl Future<Output = fidl::Result<Status>> {
        self.host.set_discoverable(discoverable)
    }

    pub fn enable_background_scan(&self, enable: bool) -> bt::Result<()> {
        self.host.enable_background_scan(enable)
    }
}

// TODO - This should perhaps be processed at the dispatcher level? Only the first requires
// modifying the adapter, and that could be done by the dispatcher?
// TODO - OR, we could just forward everything that isn't an AdapterStateChanged?
pub async fn run_host(&mut self, event: HostEvent, dispatcher: HostDispatcher) -> fidl::Result<()> {
    match event {
        OnAdapterStateChanged{ state } => {
            self.info.state = Some(Box::new(clone_host_state(&state)));
        }
        OnDeviceUpdated{ device } => dispatcher.on_device_updated(device),
        OnDeviceRemoved{ identifier } => dispatcher.on_device_removed(identifier),
        OnNewBondingData{ data } => {
            fx_log_info!("Received bonding data");
            if let Err(e) = dispatcher.store_bond(data) {
                fx_log_err!("Failed to persist bonding data: {:#?}", e);
            }
        }
    };
}
