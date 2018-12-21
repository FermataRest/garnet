// Copyright 2017 The Fuchsia Authors. All rights reserved.
// Use of this source code is governed by a BSD-style license that can be
// found in the LICENSE file.

#ifndef GARNET_DRIVERS_BLUETOOTH_LIB_GAP_CONNECTION_REF_H_
#define GARNET_DRIVERS_BLUETOOTH_LIB_GAP_CONNECTION_REF_H_

#include <lib/fit/function.h>

class ConnectionRef final {
 public:
  // Destroying this object releases its reference to the underlying connection.
  ~ConnectionRef();

  // Releases this object's reference to the underlying connection.
  void Release();

  // Returns true if the underlying connection is still active.
  bool Active() const { return active_; }

  // Sets a callback to be called when the underlying connection is closed.
  void SetClosedCallback(fit::closure callback) { closed_cb_ = std::move(callback); }

  const std::string& DeviceId() const { return device_id_; }
  hci::ConnectionHandle Connection() const { return handle_; }

 private:
  using ReleaseCallback = fit::function<void(ConnectionRef)>;

  ConnectionRef(const std::string& device_id,
                         hci::ConnectionHandle handle,
                         ReleaseCallback release_cb);

  // Called when the underlying connection is closed. Notifies |closed_cb_|.
  void MarkClosed();

  bool active_;
  std::string device_id_;
  hci::ConnectionHandle handle_;
  fit::closure closed_cb_;
  fit::function<void(ConnectionRef)> release_cb_;
  fxl::ThreadChecker thread_checker_;

  FXL_DISALLOW_COPY_AND_ASSIGN(ConnectionRef);
};

#endif // GARNET_DRIVERS_BLUETOOTH_LIB_GAP_CONNECTION_REF_H_
