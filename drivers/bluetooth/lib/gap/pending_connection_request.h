// Copyright 2018 The Fuchsia Authors. All rights reserved.
// Use of this source code is governed by a BSD-style license that can be
// found in the LICENSE file.

#ifndef GARNET_DRIVERS_BLUETOOTH_LIB_GAP_PENDING_CONNECTION_REQUEST_H_
#define GARNET_DRIVERS_BLUETOOTH_LIB_GAP_PENDING_CONNECTION_REQUEST_H_

namespace btlib {
namespace gap {

template <typename ConnectionType>
class PendingConnectRequest {
 public:
  using Ref = ConnectionRef<ConnectionType>;
  using OnConnectResult = fit::function<void(hci::Status, Ref)>;
  using RefFactory = fit::function<Ref()>;

  PendingConnectRequest(const common::DeviceAddress& address, OnConnectResult first_callback) : address_(address) {
    callbacks_.push_back(std::move(first_callback));
  }

  PendingConnectRequest() = default;
  ~PendingConnectRequest() = default;

  PendingConnectRequest(PendingConnectRequest&&) = default;
  PendingConnectRequest& operator=(PendingConnectRequest&&) = default;

  void AddCallback(OnConnectResult cb) {
    callbacks_.push_back(std::move(cb));
  }

  // Notifies all elements in |callbacks| with |status| and the result of
  // |generate_ref|.
  void NotifyCallbacks(hci::Status status, const RefFactory& generate_ref) {
    ZX_DEBUG_ASSERT(!callbacks_.empty());
    for (const auto& callback : callbacks_)
      callback(status, generate_ref());
  }

  const common::DeviceAddress& address() const { return address_; }

 private:
  common::DeviceAddress address_;
  std::list<OnConnectResult> callbacks_;

  FXL_DISALLOW_COPY_AND_ASSIGN(PendingConnectRequest);
};

} // namespace gap
} // namespace btlib

#endif // GARNET_DRIVERS_BLUETOOTH_LIB_GAP_PENDING_CONNECTION_REQUEST_H_
