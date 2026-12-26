// SPDX-License-Identifier: GPL-3.0-or-later

//! Camera access for obsbot4linux (design spec 3.1): the device contract, the transports,
//! the family building blocks, the models and their registry, and the sysfs enumeration.

#[cfg(unix)]
pub mod bus;
pub mod contract;
pub mod descriptions;
#[cfg(unix)]
pub mod enumeration;
pub mod error;
pub mod evidence;
pub mod family;
pub mod models;
pub mod registry;
pub mod transport;
pub mod v4l2map;
