//! Standalone host test harness for the experimental benchmark transport.
//! Run: rustc +1.97.1 --edition 2021 --test src/sentence_stage_test.rs -o /tmp/narrator-stage-test && /tmp/narrator-stage-test
#![allow(dead_code)]
#[path = "pcm_queue.rs"]
mod pcm_queue;
#[path = "sentence_stage.rs"]
mod sentence_stage;
