// Copyright 2017 The Fuchsia Authors. All rights reserved.
// Use of this source code is governed by a BSD-style license that can be
// found in the LICENSE file.

#include "bredr_connector.h"

//#include <endian.h>
//#include <zircon/assert.h>

#include "garnet/drivers/bluetooth/lib/common/log.h"
#include "garnet/drivers/bluetooth/lib/hci/defaults.h"
#include "garnet/drivers/bluetooth/lib/hci/hci.h"
#include "garnet/drivers/bluetooth/lib/hci/transport.h"
#include "garnet/drivers/bluetooth/lib/hci/util.h"
//#include "lib/fxl/time/time_delta.h"

namespace btlib {
namespace hci {

BrEdrConnector::BrEdrConnector(fxl::RefPtr<Transport> hci,
    async_dispatcher_t* dispatcher)
    : hci_(hci),
      dispatcher_(dispatcher),
      weak_ptr_factory_(this) {
  ZX_DEBUG_ASSERT(hci_);
}

BrEdrConnector::~BrEdrConnector() {
  if (request_pending())
    CancelInternal(false);
}

bool BrEdrConnector::CreateConnection(
    common::DeviceAddress remote_address,
    common::Optional<uint16_t> clock_offset, 
    common::Optional<PageScanRepetitionMode> page_scan_repetition_mode,
    StatusCallback status_callback, int64_t timeout_ms) 
{
  ZX_DEBUG_ASSERT(thread_checker_.IsCreationThreadCurrent());
  ZX_DEBUG_ASSERT(status_callback);
  ZX_DEBUG_ASSERT(timeout_ms > 0);

  if (request_pending())
    return false;
  ZX_DEBUG_ASSERT(!request_timeout_task_.is_pending());

  pending_request_ = PendingRequest(remote_address, std::move(status_callback));

  auto request = CommandPacket::New(kCreateConnection,
                                    sizeof(CreateConnectionCommandParams));
  auto params = request->mutable_view()
                    ->mutable_payload<CreateConnectionCommandParams>();

  params->bd_addr = remote_address.value();

  // Mask of allowable packet types. See PacketTypeBits in hci_constants.h for 
  // values. We enable as many as we can and expect the controller to only use
  // the one it supports
  auto allowed_packet_types =
    static_cast<PacketTypeType>(PacketTypeBits::kEnableDM1) |
    static_cast<PacketTypeType>(PacketTypeBits::kEnableDH1) |
    static_cast<PacketTypeType>(PacketTypeBits::kEnableDM3) |
    static_cast<PacketTypeType>(PacketTypeBits::kEnableDH3) |
    static_cast<PacketTypeType>(PacketTypeBits::kEnableDM5) |
    static_cast<PacketTypeType>(PacketTypeBits::kEnableDH5);
  params->packet_type = static_cast<PacketTypeType>(allowed_packet_types); 

  // The Page Scan Repetition Mode of the remote device as retrieved by Inquiry.
  // If we do not have one for the device, opt for R2 so we will send for at 
  // least 2.56s
  if (page_scan_repetition_mode)
    params->page_scan_repetition_mode = *page_scan_repetition_mode;
  else
    params->page_scan_repetition_mode = PageScanRepetitionMode::kR2; // Every 2.56 seconds

  // Reserved, must be set to 0.
  params->reserved = 0;

  // Clock Offset.  The lower 15 bits are set to the clock offset as retrieved
  // by an Inquiry. The highest bit is set to 1 if the rest of this parameter
  // is valid.
  // What if we don't have one? Use default
  if (clock_offset) {
    params->clock_offset = *clock_offset;
  }

  // Allow Role Switch.
  // Allowed values:
  //  0x00 - No role switch allowed, this device will be the master
  //  0x01 - Role switch allowed, this device may become slave during at
  //  connection setup
  params->allow_role_switch = static_cast<uint8_t>(RoleSwitchBits::kDisallowRoleSwitch); // Do not allow role switch

  // HCI Command Status Event will be sent as our completion callback.
  auto self = weak_ptr_factory_.GetWeakPtr();
  auto complete_cb = [self, timeout_ms](auto id, const EventPacket& event) {
    ZX_DEBUG_ASSERT(event.event_code() == kCommandStatusEventCode);

    if (!self)
      return;

    Status status = event.ToStatus();
    if (!status) {
      self->OnCreateConnectionComplete(Status(status), nullptr);
      return;
    }

    // The request was started but has not completed; initiate the command
    // timeout period. NOTE: The request will complete when the controller
    // asynchronously notifies us of with a BrEdr Connection Complete event.
    self->request_timeout_task_.Cancel();
    self->request_timeout_task_.PostDelayed(async_get_default_dispatcher(),
                                            zx::msec(timeout_ms));
  };

  hci_->command_channel()->SendCommand(std::move(request), dispatcher_,
                                       complete_cb, kCommandStatusEventCode);

  return true;
}

void BrEdrConnector::OnCreateConnectionComplete(Status status,
                                                    ConnectionPtr link) {
  ZX_DEBUG_ASSERT(pending_request_);

  bt_log(TRACE, "hci-bredr", "connection complete - status: %s",
         status.ToString().c_str());

  request_timeout_task_.Cancel();

  auto status_cb = std::move(pending_request_->status_callback);
  pending_request_.reset();

  status_cb(status, std::move(link));
}

void BrEdrConnector::OnCreateConnectionTimeout() {
  ZX_DEBUG_ASSERT(pending_request_);
  bt_log(INFO, "hci-bredr", "create connection timed out: canceling request");

  CancelInternal(true);
}

void BrEdrConnector::CancelInternal(bool timed_out) {
  ZX_DEBUG_ASSERT(request_pending());

  if (pending_request_->canceled) {
    bt_log(WARN, "hci-bredr", "connection attempt already canceled!");
    return;
  }

  // At this point we do not know whether the pending connection request has
  // completed or not (it may have completed in the controller but that does not
  // mean that we have processed the corresponding BrEdr Connection Complete
  // event). Below we mark the request as canceled and tell the controller to
  // cancel its pending connection attempt.
  pending_request_->canceled = true;
  pending_request_->timed_out = timed_out;

  request_timeout_task_.Cancel();

  auto complete_cb = [](auto id, const EventPacket& event) {
    hci_is_error(event, WARN, "hci-bredr", "failed to cancel connection request");
  };
  // What packets do we send for BrEdr Connection?
  auto cancel = CommandPacket::New(kCreateConnectionCancel,
                                    sizeof(CreateConnectionCancelCommandParams));
  auto params = cancel->mutable_view()
                    ->mutable_payload<CreateConnectionCancelCommandParams>();
  params->bd_addr = pending_request_->peer_address.value();
  hci_->command_channel()->SendCommand(std::move(cancel), dispatcher_,
                                       complete_cb);
}

bool BrEdrConnector::HasPendingRequestFor(common::DeviceAddress addr) {
  return pending_request_ && (pending_request_->peer_address == addr);
}

}  // namespace hci
}  // namespace btlib
