#![allow(unused_imports)]

mod handle;
mod device;
mod playback;
mod test;

pub use handle::AudioHandle;
pub use device::{enumerate_audio_devices, set_default_audio_device, set_default_audio_device_by_type, AudioDeviceInfo, AudioDeviceState, AudioDeviceType, EndpointFormFactor};
pub use test::{test_audio_channels, test_all_audio_devices, ChannelTestConfig, AudioChannelTestResult};
pub use playback::AudioPlayback;

use windows::Win32::Foundation::ERROR_SUCCESS;
pub use crate::error::AudioError;
