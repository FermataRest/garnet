// Copyright 2017 The Fuchsia Authors. All rights reserved.
// Use of this source code is governed by a BSD-style license that can be
// found in the LICENSE file.

#include "connection_ref.h"

ConnectionRef::ConnectionRef(
    const std::string& device_id,
    hci::ConnectionHandle handle,
    ReleaseCallback release_cb
    ) : active_(true),
        device_id_(device_id),
        handle_(handle),
        release_cb_(std::move(release_cb)) {
  ZX_DEBUG_ASSERT(!device_id_.empty());
  ZX_DEBUG_ASSERT(manager_);
  ZX_DEBUG_ASSERT(handle_);
}

ConnectionRef::~ConnectionRef() {
  ZX_DEBUG_ASSERT(thread_checker_.IsCreationThreadCurrent());

  if (active_) {
    Release();
  }
};

void ConnectionRef::Release() {
  ZX_DEBUG_ASSERT(thread_checker_.IsCreationThreadCurrent());
  ZX_DEBUG_ASSERT(active_);

  active_ = false;
  release_cb_(this);
}

void ConnectionRef::MarkClosed() {
  active_ = false;
  if (closed_cb_) {
    // Move the callback out of |closed_cb_| to prevent it from deleting itself
    // by deleting |this|.
    auto f = std::move(closed_cb_);
    f();
  }
}
