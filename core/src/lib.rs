//! The Fennec domain: what a conversation, a plan and a report are, how they change, and what an
//! interface shows of them. Nothing here touches the disk, the network or a clock.

#![cfg_attr(test, allow(clippy::unwrap_used))]

pub mod changes;
pub mod command;
pub mod context;
pub mod conversation;
pub mod factory;
pub mod filed;
pub mod filing;
pub mod handed;
pub mod host;
pub mod learn;
pub mod library;
pub mod live;
pub mod machine;
pub mod mcp;
pub mod memory;
pub mod mind;
pub mod past;
pub mod plan;
pub mod prepared;
pub mod prompts;
pub mod ran;
pub mod reading;
pub mod recheck;
pub mod remark;
pub mod reply;
pub mod report;
pub mod rewind;
pub mod servers;
pub mod shortcut;
pub mod skill;
pub mod spent;
pub mod step;
pub mod summing;
pub mod text;
pub mod told;
pub mod view;
pub mod waiting;
