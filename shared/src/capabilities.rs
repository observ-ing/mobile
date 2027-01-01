//! Capabilities specific to this app: the device's location, uploads that
//! include photo files the core never loads into memory, and waiting.

use std::future::Future;

use crux_core::{Command, Request, capability::Operation, command::RequestBuilder};
use facet::Facet;
use serde::{Deserialize, Serialize};

#[derive(Facet, Serialize, Deserialize, Clone, Copy, Debug, PartialEq)]
pub struct Fix {
    pub latitude: f64,
    pub longitude: f64,
    pub accuracy_meters: Option<i32>,
}

#[derive(Facet, Serialize, Deserialize, Clone, Debug, PartialEq, Eq)]
#[repr(C)]
pub enum LocationOperation {
    /// Ask for the device's current position, prompting for permission if
    /// the user has not been asked yet.
    GetCurrent,
}

#[derive(Facet, Serialize, Deserialize, Clone, Debug, PartialEq)]
#[repr(C)]
pub enum LocationResult {
    Fix(Fix),
    /// Permission denied, location services off, or no fix in time.
    Unavailable,
}

impl Operation for LocationOperation {
    type Output = LocationResult;
}

#[must_use]
pub fn current_location<Effect, Event>()
-> RequestBuilder<Effect, Event, impl Future<Output = Option<Fix>>>
where
    Effect: Send + From<Request<LocationOperation>> + 'static,
    Event: Send + 'static,
{
    Command::request_from_shell(LocationOperation::GetCurrent).map(|result| match result {
        LocationResult::Fix(fix) => Some(fix),
        LocationResult::Unavailable => None,
    })
}

#[derive(Facet, Serialize, Deserialize, Clone, Debug, PartialEq, Eq)]
#[repr(C)]
pub enum FileOperation {
    /// Send `json` (an object) to `url` with an `Authorization: Bearer` header,
    /// after adding an `images` array holding each photo in `photo_paths` as
    /// `{"data": <base64>, "mimeType": <type>}`. With no photos the body is
    /// sent as given.
    Submit {
        method: String,
        url: String,
        token: String,
        json: String,
        photo_paths: Vec<String>,
    },
    /// Send `json` (an object) to `url` as [`FileOperation::Submit`] does,
    /// with `POST`, after adding `image`, the photo at `photo_url` as a
    /// base64 JPEG no more than `max_pixels` on a side. The URL is `https:`
    /// (or `http:`) for a photo on the server, or `file:` for one on the
    /// device. The answer can take the better part of a minute.
    SubmitPhoto {
        url: String,
        token: String,
        json: String,
        photo_url: String,
        max_pixels: u32,
    },
    /// Delete photo files that no draft refers to any more.
    Delete { photo_paths: Vec<String> },
}

#[derive(Facet, Serialize, Deserialize, Clone, Debug, PartialEq, Eq)]
#[repr(C)]
pub enum FileResult {
    /// The server answered, with any status.
    Response {
        status: u16,
        body: String,
    },
    /// The request never got an answer (offline, timeout). Worth trying
    /// again later.
    Failed {
        message: String,
    },
    /// The request couldn't be made from what is on this device, such as a
    /// missing photo. Trying again won't help.
    Unsendable {
        message: String,
    },
    Deleted,
}

impl Operation for FileOperation {
    type Output = FileResult;
}

#[must_use]
pub fn file_request<Effect, Event>(
    operation: FileOperation,
) -> RequestBuilder<Effect, Event, impl Future<Output = FileResult>>
where
    Effect: Send + From<Request<FileOperation>> + 'static,
    Event: Send + 'static,
{
    Command::request_from_shell(operation)
}

/// Wait, so the core can check on something again later.
#[derive(Facet, Serialize, Deserialize, Clone, Debug, PartialEq, Eq)]
pub struct DelayOperation {
    pub millis: u64,
}

#[derive(Facet, Serialize, Deserialize, Clone, Debug, PartialEq, Eq)]
#[repr(C)]
pub enum DelayResult {
    Elapsed,
}

impl Operation for DelayOperation {
    type Output = DelayResult;
}

#[must_use]
pub fn delay<Effect, Event>(
    millis: u64,
) -> RequestBuilder<Effect, Event, impl Future<Output = DelayResult>>
where
    Effect: Send + From<Request<DelayOperation>> + 'static,
    Event: Send + 'static,
{
    Command::request_from_shell(DelayOperation { millis })
}
