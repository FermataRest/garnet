// Copyright 2018 The Fuchsia Authors. All rights reserved.
// Use of this source code is governed by a BSD-style license that can be
// found in the LICENSE file.

//#![deny(warnings)]
#![feature(
    futures_api,
    pin,
    arbitrary_self_types,
    await_macro,
    async_await
)]

use failure::Error;

mod host_dispatcher;
mod types;
mod host;

fn main() -> Result<(), Error> {
    Ok(())
}
