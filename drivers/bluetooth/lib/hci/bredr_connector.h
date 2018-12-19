// Copyright 2017 The Fuchsia Authors. All rights reserved.
// Use of this source code is governed by a BSD-style license that can be
// found in the LICENSE file.

#ifndef GARNET_DRIVERS_BLUETOOTH_LIB_HCI_BREDR_CONNECTOR_H_
#define GARNET_DRIVERS_BLUETOOTH_LIB_HCI_BREDR_CONNECTOR_H_

#include "garnet/drivers/bluetooth/lib/common/device_address.h"

//#include <memory>

#include <lib/async/cpp/task.h>
#include <lib/async/dispatcher.h>
#include <lib/fit/function.h>

#include "garnet/drivers/bluetooth/lib/common/device_address.h"
#include "garnet/drivers/bluetooth/lib/common/optional.h"
#include "garnet/drivers/bluetooth/lib/hci/pending_connection_request.h"
#include "garnet/drivers/bluetooth/lib/hci/status.h"
#include "garnet/drivers/bluetooth/lib/hci/transport.h"
//#include "garnet/drivers/bluetooth/lib/hci/command_channel.h"
//#include "garnet/drivers/bluetooth/lib/hci/connection.h"
//#include "garnet/drivers/bluetooth/lib/hci/connection_parameters.h"
//#include "garnet/drivers/bluetooth/lib/hci/control_packets.h"
#include "garnet/drivers/bluetooth/lib/hci/hci_constants.h"
//#include "lib/fxl/functional/cancelable_callback.h"
//#include "lib/fxl/macros.h"
#include "lib/fxl/memory/ref_ptr.h"
#include "lib/fxl/memory/weak_ptr.h"
#include "lib/fxl/synchronization/thread_checker.h"

namespace btlib {
namespace hci {

// A BrEdrConnector abstracts over the HCI commands and events involved in
// initiating a direct link-layer connection with a peer device. This class also
// provides a way for a delegate to be notified when a connection is initiated
// by a remote. This class is the Bluetooth Classic analogue of the
// LowEnergyConnector
class BrEdrConnector {
  using StatusCallback = fit::function<void(Status status, ConnectionPtr link)>;

 public:
  BrEdrConnector(fxl::RefPtr<Transport> hci, async_dispatcher_t* dispatcher);

  ~BrEdrConnector();
  bool CreateConnection(
      const common::DeviceAddress remote_address,
      common::Optional<uint16_t> clock_offset,
      common::Optional<PageScanRepetitionMode> page_scan_repetition_mode,
      StatusCallback status_callback,
      int64_t timeout_ms);

  // Returns true if a connection request is currently pending.
  bool request_pending() const { return pending_request_.has_value(); }

  bool HasPendingRequestFor(common::DeviceAddress addr);

  // Called when a BrEdr Create Connection request has completed.
  void OnCreateConnectionComplete(Status status, ConnectionPtr link);

 private:
  // TODO(nickpollard) extract into a separate file
  /*
  struct PendingRequest {
    PendingRequest() = default;
    PendingRequest(const common::DeviceAddress& peer_address,
                   StatusCallback status_callback) :
      peer_address(peer_address),
      status_callback(std::move(status_callback)) {}

    bool canceled;
    bool timed_out;
    common::DeviceAddress peer_address;
    StatusCallback status_callback;
  };
  */

  // Called when a BrEdr Create Connection request has timed out.
  void OnCreateConnectionTimeout();

  void CancelInternal(bool timed_out);

  // The HCI transport.
  fxl::RefPtr<Transport> hci_;

  // Task runner for all asynchronous tasks.
  async_dispatcher_t* dispatcher_;

  // The currently pending request.
  fit::optional<PendingConnectionRequest> pending_request_;

  // Task that runs when a request to create connection times out. We do not
  // rely on CommandChannel's timer since that request completes when we receive
  // the HCI Command Status event.
  async::TaskClosureMethod<BrEdrConnector,
                           &BrEdrConnector::OnCreateConnectionTimeout>
                               request_timeout_task_{this};

  fxl::ThreadChecker thread_checker_;

  // Keep this as the last member to make sure that all weak pointers are
  // invalidated before other members get destroyed.
  fxl::WeakPtrFactory<BrEdrConnector> weak_ptr_factory_;

  FXL_DISALLOW_COPY_AND_ASSIGN(BrEdrConnector);
};

}  // namespace hci
}  // namespace btlib

#endif  // GARNET_DRIVERS_BLUETOOTH_LIB_HCI_BREDR_CONNECTOR_H_
