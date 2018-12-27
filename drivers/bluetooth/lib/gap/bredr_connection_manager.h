// Copyright 2018 The Fuchsia Authors. All rights reserved.
// Use of this source code is governed by a BSD-style license that can be
// found in the LICENSE file.

#ifndef GARNET_DRIVERS_BLUETOOTH_LIB_GAP_BREDR_CONNECTION_MANAGER_H_
#define GARNET_DRIVERS_BLUETOOTH_LIB_GAP_BREDR_CONNECTION_MANAGER_H_

#include "lib/fxl/memory/weak_ptr.h"

#include "garnet/drivers/bluetooth/lib/data/domain.h"
#include "garnet/drivers/bluetooth/lib/gap/bredr_interrogator.h"
#include "garnet/drivers/bluetooth/lib/gap/connection_ref.h"
#include "garnet/drivers/bluetooth/lib/gap/remote_device.h"
#include "garnet/drivers/bluetooth/lib/hci/bredr_connector.h"
#include "garnet/drivers/bluetooth/lib/hci/command_channel.h"
#include "garnet/drivers/bluetooth/lib/hci/connection.h"
#include "garnet/drivers/bluetooth/lib/hci/control_packets.h"

namespace btlib {

namespace hci {
class SequentialCommandRunner;
class Transport;
}  // namespace hci

namespace gap {

class PairingDelegate;
class RemoteDeviceCache;
class BrEdrConnection;

class BrEdrConnection {
  public:
    using RefInner = ConnectionRefInner<BrEdrConnection>;
    using Ref = ConnectionRef<BrEdrConnection>;

    BrEdrConnection(const std::string& id,
                    std::unique_ptr<hci::Connection> link)
    : id_(id),
      link_(std::move(link)) {}
    BrEdrConnection() = default;
    ~BrEdrConnection() = default;

    BrEdrConnection(BrEdrConnection&&) = default;
    BrEdrConnection& operator=(BrEdrConnection&&) = default;

    const std::string& device_id() const { return id_; }
    hci::Connection* link() const { return link_.get(); }

    Ref AddRef() {
      auto conn_ref = std::make_unique<RefInner>(id_, link_->handle(), *this); 
      ZX_ASSERT(conn_ref);
      refs_.insert(conn_ref.get());

      bt_log(TRACE, "gap-bredr", "added ref (handle %#.4x, count: %lu)",
             link_->handle(), ref_count());

      return conn_ref;
    }

    size_t ref_count() const { return refs_.size(); }

    void DropRef(RefInner* ref) {
      ZX_DEBUG_ASSERT(ref);

      __UNUSED size_t res = refs_.erase(ref);
      ZX_DEBUG_ASSERT_MSG(res == 1u, "DropRef called with wrong connection reference");
      bt_log(TRACE, "gap-bredr", "dropped ref (handle: %#.4x, count: %lu)", link_->handle(), ref_count());
    }

    void CloseRefs() {
      for (auto* ref : refs_)
        ref->MarkClosed();

      refs_.clear();
    }

  private:
    std::string id_;
    std::unique_ptr<hci::Connection> link_;

    // BrEdrConnectionManager is responsible for making sure that these
    // pointers are always valid.
    std::unordered_set<RefInner*> refs_;
};

// Manages all activity related to connections in the BR/EDR section of the
// controller, including whether the device can be connected to, incoming
// connections, and initiating connections.
class BrEdrConnectionManager final {
 public:
  BrEdrConnectionManager(fxl::RefPtr<hci::Transport> hci,
                         RemoteDeviceCache* device_cache,
                         fbl::RefPtr<data::Domain> data_domain,
                         bool use_interlaced_scan,
                         hci::BrEdrConnector* connector);
  ~BrEdrConnectionManager();

  // Set whether this host is connectable
  void SetConnectable(bool connectable, hci::StatusCallback status_cb);

  // Assigns a new PairingDelegate to handle BR/EDR authentication challenges.
  // Replacing an existing pairing delegate cancels all ongoing pairing
  // procedures. If a delegate is not set then all pairing requests will be
  // rejected.
  void SetPairingDelegate(fxl::WeakPtr<PairingDelegate> delegate);

  // Retrieves the device id that is connected to the connection |handle|.
  std::string GetPeerId(hci::ConnectionHandle handle) const;

  using ConnectionResultCallback =
      fit::function<void(hci::Status, BrEdrConnection::Ref)>;
  bool Connect(const std::string& device_identifier,
               ConnectionResultCallback callback);

 private:
  class PendingRequestData {
   public:
    PendingRequestData(const common::DeviceAddress& address,
                       ConnectionResultCallback first_callback);
    PendingRequestData() = default;
    ~PendingRequestData() = default;

    PendingRequestData(PendingRequestData&&) = default;
    PendingRequestData& operator=(PendingRequestData&&) = default;

    void AddCallback(ConnectionResultCallback cb) {
      callbacks_.push_back(std::move(cb));
    }

    // Notifies all elements in |callbacks| with |status| and the result of
    // |func|.
    using RefFunc = fit::function<BrEdrConnection::Ref()>;
    void NotifyCallbacks(hci::Status status, const RefFunc& func);

    const common::DeviceAddress& address() const { return address_; }

   private:
    common::DeviceAddress address_;
    std::list<ConnectionResultCallback> callbacks_;

    FXL_DISALLOW_COPY_AND_ASSIGN(PendingRequestData);
  };

  // Reads the controller page scan settings.
  void ReadPageScanSettings();

  // Writes page scan parameters to the controller.
  // If |interlaced| is true, and the controller does not support interlaced
  // page scan mode, standard mode is used.
  void WritePageScanSettings(uint16_t interval,
                             uint16_t window,
                             bool interlaced,
                             hci::StatusCallback cb);

  // Helper to register an event handler to run.
  hci::CommandChannel::EventHandlerId AddEventHandler(
      const hci::EventCode& code, hci::CommandChannel::EventCallback cb);

  // Called when a ConnectionRequest event is received.
  void OnConnectionRequest(const hci::EventPacket& event);

  // Called when a ConnectionComplete event is received.
  void OnConnectionComplete(const hci::EventPacket& event);

  // Called when a DisconnectComplete event is received.
  void OnDisconnectionComplete(const hci::EventPacket& event);

  // Called when an IO Capabilies Reqeust event is received.
  void OnIOCapabilitiesRequest(const hci::EventPacket& event);

  // Called when an User Confirmation Reqeust event is received.
  void OnUserConfirmationRequest(const hci::EventPacket& event);

  // Called by |connector_| when a new locally initiated BrEdr connection has 
  // been created.
  void RegisterLocalInitiatedLink(hci::ConnectionPtr link);
  void TryCreateNextConnection();
  void OnConnectResult(const std::string& device_identifier, hci::Status status, hci::ConnectionPtr link);
  BrEdrConnection::Ref AddConnectionRef(const std::string& device_id);
  void RequestCreateConnection(RemoteDevice* peer);
  void InitializeConnection(common::DeviceAddress addr, std::unique_ptr<hci::Connection> link, bool locally_initiated);
  void OnLocallyInitiatedConnection(RemoteDevice* peer);

  // Updates |cache_| with the given |link| and returns the corresponding
  // RemoteDevice.
  //
  // Creates a new RemoteDevice if |link| matches a peer that did not
  // previously exist in the cache. Otherwise this updates and returns an
  // existing RemoteDevice.
  //
  // The returned device is marked as non-temporary and its connection
  // parameters are updated.
  //
  // Called by RegisterLocalInitiatedLink().
  RemoteDevice* UpdateRemoteDeviceWithLink(const hci::Connection& link);

  using ConnectionMap =
  std::unordered_map<hci::ConnectionHandle, BrEdrConnection>;

  ConnectionMap::iterator FindConnection(const std::string& device_id);

  fxl::RefPtr<hci::Transport> hci_;
  std::unique_ptr<hci::SequentialCommandRunner> hci_cmd_runner_;

  // Device cache is used to look up parameters for connecting to devices and
  // update the state of connected devices as well as introduce unknown devices.
  // This object must outlive this instance.
  RemoteDeviceCache* cache_;

  fbl::RefPtr<data::Domain> data_domain_;

  // Interregator for new connections to pass.
  BrEdrInterrogator interrogator_;

  // Holds the connections that are active.
  ConnectionMap connections_;

  // Handler ID for connection events
  hci::CommandChannel::EventHandlerId conn_complete_handler_id_;
  hci::CommandChannel::EventHandlerId conn_request_handler_id_;
  hci::CommandChannel::EventHandlerId disconn_cmpl_handler_id_;

  // Handler IDs for pairing events
  hci::CommandChannel::EventHandlerId io_cap_req_handler_id_;
  hci::CommandChannel::EventHandlerId user_conf_handler_id_;

  // The current page scan parameters of the controller.
  // Set to 0 when non-connectable.
  uint16_t page_scan_interval_;
  uint16_t page_scan_window_;
  hci::PageScanType page_scan_type_;
  bool use_interlaced_scan_;

  // Outstanding connection requests based on remote device ID.
  std::unordered_map<std::string, PendingRequestData> pending_requests_;

  // |connector_| must out-live this connection manager. Owned by the 
  // gap::Adapter which also owns this, and ensures this is cleaned up first
  hci::BrEdrConnector* connector_; // weak

  // Time after which a connection attempt is considered to have timed out. This
  // is configurable to allow unit tests to set a shorter value.
  int64_t request_timeout_ms_;

  // The dispatcher that all commands are queued on.
  async_dispatcher_t* dispatcher_;

  // Keep this as the last member to make sure that all weak pointers are
  // invalidated before other members get destroyed.
  fxl::WeakPtrFactory<BrEdrConnectionManager> weak_ptr_factory_;

  FXL_DISALLOW_COPY_AND_ASSIGN(BrEdrConnectionManager);
};

}  // namespace gap
}  // namespace btlib

#endif  // GARNET_DRIVERS_BLUETOOTH_LIB_GAP_BREDR_CONNECTION_MANAGER_H_
