// Copyright 2017 The Fuchsia Authors. All rights reserved.
// Use of this source code is governed by a BSD-style license that can be
// found in the LICENSE file.

#include "connection_ref.h"

/*
ConnectionRefInner::ConnectionRefInner(
    const std::string& device_id,
    hci::ConnectionHandle handle,
    //ReleaseCallback release_cb
    ConnectionType& connection)
    ) : active_(true),
        device_id_(device_id),
        handle_(handle),
        //release_cb_(std::move(release_cb))
        connection_(connection)
{
  ZX_DEBUG_ASSERT(!device_id_.empty());
  ZX_DEBUG_ASSERT(manager_);
  ZX_DEBUG_ASSERT(handle_);
}

ConnectionRefInner::~ConnectionRefInner() {
  ZX_DEBUG_ASSERT(thread_checker_.IsCreationThreadCurrent());

  if (active_)
    Release();
};

void ConnectionRefInner::Release() {
  ZX_DEBUG_ASSERT(thread_checker_.IsCreationThreadCurrent());
  ZX_DEBUG_ASSERT(active_);

  active_ = false;
  connection_->DropRef(ref);
}

void ConnectionRefInner::MarkClosed() {
  active_ = false;
  if (closed_cb_) {
    // Move the callback out of |closed_cb_| to prevent it from deleting itself
    // by deleting |this|.
    auto on_close = std::move(closed_cb_);
    on_close();
  }
}
*/
