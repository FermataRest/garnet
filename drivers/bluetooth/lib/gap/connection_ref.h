// Copyright 2017 The Fuchsia Authors. All rights reserved.
// Use of this source code is governed by a BSD-style license that can be
// found in the LICENSE file.

#ifndef GARNET_DRIVERS_BLUETOOTH_LIB_GAP_CONNECTION_REF_H_
#define GARNET_DRIVERS_BLUETOOTH_LIB_GAP_CONNECTION_REF_H_

#include <lib/fit/function.h>

#include "garnet/drivers/bluetooth/lib/hci/connection.h"

// A |ConnectionRef| is a handle that clients can keep to access an underlying
// Connection. Once all |ConnectionRef|s are closed, the connection will also be
// closed.
//
// The Connection can also be closed whilst 1 more clients have ConnectionRefs,
// therefore the Connection is not always guaranteed to be active even if you
// are holding a ConnectionRef.
//
// ConnectionRefs themselves are technically unique_ptrs to an underlying 
// ConnectionRefInner object

namespace btlib {
namespace gap {

template <typename ConnectionType>
  class ConnectionRefInner final {
   public:
    // Releases this object's reference to the underlying connection.
    void Release();
  
    // Sets a callback to be called when the underlying connection is closed.
    void set_closed_callback(fit::closure callback) { closed_cb_ = std::move(callback); }
  
    // Returns true if the underlying connection is still active.
    bool Active() const { return active_; }

    // Destroying this object releases its reference to the underlying connection.
    ~ConnectionRefInner();
  
    const std::string& device_identifier() const { return device_id_; }
    hci::ConnectionHandle Connection() const { return handle_; }
  
    // Called when the underlying connection is closed. Notifies |closed_cb_|.
    void MarkClosed();

    ConnectionRefInner(const std::string& device_id,
                          hci::ConnectionHandle handle,
                          ConnectionType& connection);
   private:
    bool active_;
    std::string device_id_;
    hci::ConnectionHandle handle_;
    fit::closure closed_cb_;
    //fit::function<void(ConnectionRefInner)> release_cb_;
    fxl::ThreadChecker thread_checker_;
    // ConnectionType must be a type with a `DropRef` method
    // Guaranteed to be valid whilst this ref is valid
    ConnectionType& connection_; 
  
    FXL_DISALLOW_COPY_AND_ASSIGN(ConnectionRefInner);
  };

template<typename C>
using ConnectionRef = std::unique_ptr<ConnectionRefInner<C>>;

template<typename C>
ConnectionRefInner<C>::ConnectionRefInner(
    const std::string& device_id,
    hci::ConnectionHandle handle,
    C& connection) : active_(true),
        device_id_(device_id),
        handle_(handle),
        connection_(connection)
{
  ZX_DEBUG_ASSERT(!device_id_.empty());
  ZX_DEBUG_ASSERT(handle_);
}

template<typename C> ConnectionRefInner<C>::~ConnectionRefInner() {
  ZX_DEBUG_ASSERT(thread_checker_.IsCreationThreadCurrent());

  if (active_)
    Release();
};

template<typename C> void ConnectionRefInner<C>::Release() {
  ZX_DEBUG_ASSERT(thread_checker_.IsCreationThreadCurrent());
  ZX_DEBUG_ASSERT(active_);

  active_ = false;
  connection_.DropRef(this);
}

template<typename C> void ConnectionRefInner<C>::MarkClosed() {
  active_ = false;
  if (closed_cb_) {
    // Move the callback out of |closed_cb_| to prevent it from deleting itself
    // by deleting |this|.
    auto on_close = std::move(closed_cb_);
    on_close();
  }
}

} // namespace gap
} // namespace btlib

#endif // GARNET_DRIVERS_BLUETOOTH_LIB_GAP_CONNECTION_REF_H_
