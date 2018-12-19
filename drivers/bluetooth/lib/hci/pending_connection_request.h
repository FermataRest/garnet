// Copyright 2017 The Fuchsia Authors. All rights reserved.
// Use of this source code is governed by a BSD-style license that can be
// found in the LICENSE file.

#ifndef GARNET_DRIVERS_BLUETOOTH_LIB_HCI_PENDING_CONNECTION_REQUEST_H_
#define GARNET_DRIVERS_BLUETOOTH_LIB_HCI_PENDING_CONNECTION_REQUEST_H_

#include "garnet/drivers/bluetooth/lib/hci/connection.h"
#include "garnet/drivers/bluetooth/lib/hci/status.h"

namespace btlib {
namespace hci {

// Three possible states the request can be in
enum RequestState {
  // The connection request is still pending
  kPending,
  // The connection request was intentionally cancelled
  kCancelled,
  // The connection request timed out whilst waiting for a response
  kTimedOut
};

// This class represents a Pending Request by a connector (LE or BREDR) to 
// initiate an outgoing connection. It tracks the state of that request and
// is responsible for running a call back when the connection status updates
class PendingConnectionRequest {
  using StatusCallback = fit::function<void(Status status, ConnectionPtr link)>;

 public:
  PendingConnectionRequest() = default;
  PendingConnectionRequest( const common::DeviceAddress& peer, 
                            StatusCallback status_callback     ) :
    state_(RequestState::kPending),
    peer_address_(peer),
    on_status_(std::move(status_callback)) {}

  // Has the request been aborted by timeout or intentional cancellation
  bool WasAborted() const { return state_ == kCancelled | state_ == kTimedOut; }
  bool TimedOut() const { return state_ == kTimedOut; }

  // Update the state of this request
  void Cancel() { state_ = RequestState::kCancelled; }
  void Timeout() { state_ = RequestState::kTimedOut; }
  StatusCallback&& OnStatus() && { return std::move(on_status_); }

  const common::DeviceAddress& PeerAddress() const { return peer_address_; }

 private:
  RequestState state_;
  common::DeviceAddress peer_address_;
  StatusCallback on_status_;
};

}; // namespace btlib
}; // namespace hci 
#endif  // GARNET_DRIVERS_BLUETOOTH_LIB_HCI_PENDING_CONNECTION_REQUEST_H_
