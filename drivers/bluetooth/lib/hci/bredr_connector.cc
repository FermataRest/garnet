// Copyright 2017 The Fuchsia Authors. All rights reserved.
// Use of this source code is governed by a BSD-style license that can be
// found in the LICENSE file.

#include "bredr_connector.h"

#include "garnet/drivers/bluetooth/lib/common/log.h"
#include "garnet/drivers/bluetooth/lib/hci/defaults.h"
#include "garnet/drivers/bluetooth/lib/hci/hci.h"
#include "garnet/drivers/bluetooth/lib/hci/transport.h"
#include "garnet/drivers/bluetooth/lib/hci/util.h"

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

  pending_request_ = PendingConnectionRequest(remote_address, std::move(status_callback));

  auto request = CommandPacket::New(kCreateConnection, sizeof(CreateConnectionCommandParams));
  auto params = request->mutable_view() ->mutable_payload<CreateConnectionCommandParams>();

  params->bd_addr = remote_address.value();
  params->packet_type = EnableAllPacketTypes; 

  // The Page Scan Repetition Mode of the remote device as retrieved by Inquiry.
  // If we do not have one for the device, opt for R2 so we will send for at 
  // least 2.56s
  if (page_scan_repetition_mode)
    params->page_scan_repetition_mode = *page_scan_repetition_mode;
  else
    params->page_scan_repetition_mode = PageScanRepetitionMode::kR2; // Every 2.56 seconds

  params->reserved = 0; // Reserved, must be set to 0.

  // Clock Offset.  The lower 15 bits are set to the clock offset as retrieved
  // by an Inquiry. The highest bit is set to 1 if the rest of this parameter
  // is valid. If we don't have one, use the default.
  if (clock_offset) {
    params->clock_offset = *clock_offset;
  }

  params->allow_role_switch = static_cast<uint8_t>(RoleSwitchBits::kDisallowRoleSwitch); // Do not allow role switch

  // HCI Command Status Event will be sent as our completion callback.
  auto self = weak_ptr_factory_.GetWeakPtr();
  auto complete_cb = [self, timeout_ms](auto id, const EventPacket& event) {
    ZX_DEBUG_ASSERT(event.event_code() == kCommandStatusEventCode);

    if (!self) return;

    Status status = event.ToStatus();
    if (!status) {
      self->OnCreateConnectionComplete(Status(status), nullptr);
      return;
    }

    // The request was started but has not completed; initiate the command
    // timeout period. NOTE: The request will complete when the controller
    // asynchronously notifies us of with a BrEdr Connection Complete event.
    self->request_timeout_task_.Cancel();
    self->request_timeout_task_.PostDelayed(async_get_default_dispatcher(), zx::msec(timeout_ms));
  };

  hci_->command_channel()->SendCommand(std::move(request), dispatcher_, complete_cb, kCommandStatusEventCode);

  return true;
}

void BrEdrConnector::OnCreateConnectionComplete(Status status, ConnectionPtr link) {
  ZX_DEBUG_ASSERT(pending_request_);
  bt_log(TRACE, "hci-bredr", "connection complete - status: %s", status.ToString().c_str());

  request_timeout_task_.Cancel();

  if (!status) {
    // The "Unknown Connect Identifier" error code is returned if this event
    // was sent due to a successful cancelation via the
    // HCI_LE_Create_Connection_Cancel command (sent by Cancel()).
    if (pending_request_->TimedOut()) {
      status = Status(common::HostError::kTimedOut);
    } else if (status.protocol_error() == StatusCode::kUnknownConnectionId) {
      status = Status(common::HostError::kCanceled);
    }
  }

  auto status_cb = std::move(pending_request_).value().OnStatus();
  pending_request_.reset();
  status_cb(status, std::move(link));
}

void BrEdrConnector::OnCreateConnectionTimeout() {
  // TODO(nickpollard)
  printf("CANCELLED!\n");
  ZX_DEBUG_ASSERT(pending_request_);
  bt_log(INFO, "hci-bredr", "create connection timed out: canceling request");
  CancelInternal(true);
}

void BrEdrConnector::CancelInternal(bool timed_out) {
  ZX_DEBUG_ASSERT(request_pending());

  if (pending_request_->WasAborted()) {
    bt_log(WARN, "hci-bredr", "connection attempt already canceled!");
    return;
  }

  // At this point we do not know whether the pending connection request has
  // completed or not (it may have completed in the controller but that does not
  // mean that we have processed the corresponding BrEdr Connection Complete
  // event). Below we mark the request as canceled and tell the controller to
  // cancel its pending connection attempt.
  if (timed_out) pending_request_->Timeout();
  else pending_request_->Cancel();

  request_timeout_task_.Cancel();

  auto complete_cb = [](auto id, const EventPacket& event) {
    hci_is_error(event, WARN, "hci-bredr", "failed to cancel connection request");
    // TODO(nickpollard) - call our actuall callback
  };
  // What packets do we send for BrEdr Connection?
  auto cancel = CommandPacket::New(kCreateConnectionCancel, sizeof(CreateConnectionCancelCommandParams));
  auto params = cancel->mutable_view()->mutable_payload<CreateConnectionCancelCommandParams>();
  params->bd_addr = pending_request_->PeerAddress().value();
  hci_->command_channel()->SendCommand(std::move(cancel), dispatcher_, complete_cb);
}

bool BrEdrConnector::HasPendingRequestFor(common::DeviceAddress addr) {
  return pending_request_ && (pending_request_->PeerAddress() == addr);
}

}  // namespace hci
}  // namespace btlib
