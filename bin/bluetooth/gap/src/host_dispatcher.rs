// Copyright 2018 The Fuchsia Authors. All rights reserved.
// Use of this source code is governed by a BSD-style license that can be
// found in the LICENSE file.

use failure::Error;
use fuchsia_async::{self as fasync, TimeoutExt};
use fuchsia_syslog::{fx_log, fx_log_err, fx_log_info, fx_log_warn};
use fuchsia_vfs_watcher as vfs_watcher;
use fuchsia_vfs_watcher::{WatchEvent, WatchMessage};
use fuchsia_zircon as zx;
use fuchsia_zircon::Duration;
use futures::TryStreamExt;
use futures::{task::{LocalWaker, Waker}, Future, Poll, TryFutureExt};
use parking_lot::RwLock;
use std::collections::HashMap;
use std::marker::Unpin;
use std::sync::{Arc, Weak};

/// --- THE NEW BT-GAP ---

/// The HostDispatcher acts as a proxy aggregating multiple HostAdapters
/// It appears as a Host to higher level systems, and is responsible for
/// routing commands to the appropriate HostAdapter

pub struct HostDispatcher {
    // Adapters under management
    adapters: HashMap<AdapterId, HostAdapter>

    // Discovery
    discovery: DiscoveryState;
    discovery_clients: Set<DiscoveryClient>;

    // Discoverable
    discoverable: DiscoverableState;
    discovery_clients: Set<DiscoverableRequest>;

    subscribers: Vec<Listener>;
}
enum DiscoveryState {
    Discovering,
    NotDiscovering
}
pub struct DiscoveryClient {}
pub struct HostDispatcherHandle {}

enum BTError {
    NoAdapter
}

type bt::Result<T> = std::result::Result<T,fidl_fuchsia_bluetooth::Error>

impl HostDispatcher {
    // Adapter Management
    pub fn adapters(&self) -> Vec<AdapterInfo>;
    pub fn active_adapter(&self) -> Option<AdapterInfo>;
    pub fn set_active_adapter(&mut self, id: AdapterId) -> bt::Result<()>;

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

/// A token returned to someone who has requested discovery
pub struct DiscoverySession {
    dispatcher: HostDispatcherHandle
}

impl Drop for DiscoverySession {
    fn drop(self) {
        dispatcher.stop_discovery();
    }
}

pub fn start_discovery(&mut self) -> bt::Result<DiscoverySession> {
    if adapters.non_empty() {
        self.discovery_clients += client; 
        let session = DiscoverySession{ self.handle() }
        if self.discovery == NotDiscovering {
            self.enable_discovery()
        }
        Ok(session)
    } else {
        Err(BTError::NoAdapter)
    }
}

pub fn enable_discovery(&mut self) {
    for a in self.adapters() {
        a.start_discovery()
    }
}

pub fn disable_discovery(&mut self) {
    for a in self.adapters() {
        a.stop_discovery()
    }
}

pub fn stop_discovery(&mut self) {
    assert( self.discovery == Discovering || !self.discovery_clients.contains(client) );

    self.discovery_clients -= client;
    if discovery_clients.is_empty() {
        self.disable_discovery()
    }
}

pub fn rm_adapter(&mut self, adapter: Adapter) {
    adapters -= adapter;

    if adapters.empty() {
        // terminate discovery
        disable_discovery();
        discovery_clients.notify(DiscoveryTerminated);
    }
}

pub fn start_discoverable(&Mut self) -> DiscoverableRequest {
    DiscoverableRequest{ self }
}

/// Set the active adapter for this HostDispatcher
pub fn set_active_adapter(&mut self, id: AdapterId) -> Result<()> {
    if self.adapters.contains_key(id) {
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

/// Add a new host to the dispatcher
fn add_host(&mut self, id: AdapterId, host: Adapter) {
    fx_log_info!("Host Adapter added: {:?}", host.read().get_info().identifier);
    let info = host.get_info();
    self.adapters.insert(id, host);

    // Notify Control interface clients about the new device.
    self.notify_event_listeners(|l| {
        let _res = l.send_on_adapter_updated(&mut clone_host_info(&info));
    });
}

/// Remove a host from the dispatcher
fn rm_host(&mut self, id: AdapterId, host: Adapter) {
    fx_log_info!("Host Adapter removed: {:?}", host.get_info().identifier);
}
