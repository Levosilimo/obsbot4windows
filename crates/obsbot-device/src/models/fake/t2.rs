// SPDX-License-Identifier: GPL-3.0-or-later

//! `tiny2lite`: a fake device whose reported model key is the real `tiny2lite` key, so fake
//! mode can exercise model-gated client flows (such as profile export/import) without a camera.

use crate::contract::{IdentitySource, ModelEntry, Tier, UsbId};
use crate::models::fake::{UNKNOWN_PRODUCT, VENDOR};
use crate::models::tiny2lite;
use obsbot_proto::{Description, Support};

/// A free fake product id (fake-a is 0xfa0a, fake-b is 0xfa0b, unknown is 0xfa00).
pub const PRODUCT: u16 = 0xfa0c;
const _: () = assert!(PRODUCT != UNKNOWN_PRODUCT);

pub const ENTRY: ModelEntry = ModelEntry {
    key: crate::models::fake::TINY2LITE_KEY,
    display_name: "Tiny 2 Lite (fake)",
    usb: &[UsbId {
        vendor: VENDOR,
        product: PRODUCT,
    }],
    support: Support::Tested,
    identity: IdentitySource::Query,
    firmware_query: true,
    identity_tier: Tier::FiveSeconds,
    xu_guid: None,
    selectors: &[],
    v4l2_menus: crate::v4l2map::none,
    v4l2_selector: 0,
};

pub fn description() -> Description {
    tiny2lite::description::description()
}
