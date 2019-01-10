// Copyright 2018 The Fuchsia Authors. All rights reserved.
// Use of this source code is governed by a BSD-style license that can be
// found in the LICENSE file.

#![feature(async_await, await_macro, futures_api)]

use failure::{Error, ResultExt};
use fidl::endpoints::{ServiceMarker, RequestStream};
use fidl_fidl_examples_echo::{EchoMarker, EchoRequest, EchoRequestStream};
use fuchsia_component::server::take_service_connect_stream;
use fuchsia_async as fasync;
use fuchsia_zircon as zx;
use futures::prelude::*;

use std::env;

async fn run_echo_server(chan: zx::Channel, quiet: bool) -> Result<(), Error> {
    let async_chan = fasync::Channel::from_channel(chan)?;
    let mut stream = EchoRequestStream::from_channel(async_chan);
    while let Some(EchoRequest::EchoString { value, responder }) =
        await!(stream.try_next()).context("error running echo server")?
    {
        if !quiet {
            println!("Received echo request for string {:?}", value);
        }
        responder.send(value.as_ref().map(|s| &**s)).context("error sending response")?;
        if !quiet {
            println!("echo response sent successfully");
        }
    }
    Ok(())
}

#[fasync::run_singlethreaded]
async fn main() -> Result<(), Error> {
    let quiet = env::args().any(|arg| arg == "-q");

    let fut = take_service_connect_stream()?
        .for_each_concurrent(None, async move |(name, chan)| {
            if name == EchoMarker::NAME {
                if let Err(e) = await!(run_echo_server(chan, quiet)) {
                    eprintln!("{:?}", e);
                }
            }
        });

    await!(fut);
    Ok(())
}
