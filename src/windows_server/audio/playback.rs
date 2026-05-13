use std::f32::consts::PI;
use windows::Win32::Media::Audio::{
    AUDCLNT_SHAREMODE_SHARED, AUDCLNT_STREAMFLAGS_EVENTCALLBACK,
    IAudioClient, IAudioRenderClient, WAVEFORMATEX,
    WAVE_FORMAT_PCM, IMMDevice, AUDCLNT_BUFFERFLAGS_SILENT,
};
use windows::Win32::System::Com::CLSCTX_ALL;
use windows::Win32::Foundation::{CloseHandle, HANDLE};
use windows::Win32::System::Threading::{CreateEventW, WaitForSingleObject, INFINITE};
use windows::core::{Interface, GUID, PCWSTR};

use super::{AudioError};
use crate::error::Result;

const WAVE_FORMAT_IEEE_FLOAT: u16 = 0x0003;

pub struct AudioPlayback {
    audio_client: IAudioClient,
    render_client: IAudioRenderClient,
    sample_rate: u32,
    channels: u16,
    bits_per_sample: u16,
    is_float: bool,
    event_handle: HANDLE,
    buffer_frame_count: u32,
}

impl AudioPlayback {
    pub fn new(device: &IMMDevice) -> Result<Self> {
        let audio_client: IAudioClient = unsafe {
            device.Activate(CLSCTX_ALL, None)
                .map_err(|e| AudioError::PlaybackFailed(format!("激活音频客户端失败: {}", e)))?
        };

        let mix_format = unsafe {
            audio_client.GetMixFormat()
                .map_err(|e| AudioError::PlaybackFailed(format!("获取混音格式失败: {}", e)))?
        };

        let sample_rate = unsafe { (*mix_format).nSamplesPerSec };
        let channels = unsafe { (*mix_format).nChannels };
        let bits_per_sample = unsafe { (*mix_format).wBitsPerSample };
        let format_tag = unsafe { (*mix_format).wFormatTag };
        
        let is_float = format_tag == WAVE_FORMAT_IEEE_FLOAT || 
                       (format_tag == 0xFFFE && bits_per_sample == 32);

        let buffer_duration = 10000000i64;
        
        unsafe {
            audio_client.Initialize(
                AUDCLNT_SHAREMODE_SHARED,
                AUDCLNT_STREAMFLAGS_EVENTCALLBACK,
                buffer_duration,
                0,
                mix_format,
                None,
            ).map_err(|e| AudioError::PlaybackFailed(format!("初始化音频客户端失败: {}", e)))?;
        }

        let render_client: IAudioRenderClient = unsafe {
            audio_client.GetService()
                .map_err(|e| AudioError::PlaybackFailed(format!("获取渲染客户端失败: {}", e)))?
        };

        let event_handle = unsafe {
            CreateEventW(None, false, false, PCWSTR::null())
                .map_err(|e| AudioError::PlaybackFailed(format!("创建事件失败: {}", e)))?
        };

        unsafe {
            audio_client.SetEventHandle(event_handle)
                .map_err(|e| AudioError::PlaybackFailed(format!("设置事件句柄失败: {}", e)))?;
        }

        let buffer_frame_count = unsafe {
            audio_client.GetBufferSize()
                .map_err(|e| AudioError::PlaybackFailed(format!("获取缓冲区大小失败: {}", e)))?
        };

        Ok(Self {
            audio_client,
            render_client,
            sample_rate,
            channels,
            bits_per_sample,
            is_float,
            event_handle,
            buffer_frame_count,
        })
    }

    pub fn play_test_tone(&self, frequency: f32, duration_ms: u32, channel_mask: u32, volume: f32) -> Result<()> {
        unsafe {
            let total_samples = (self.sample_rate as f32 * duration_ms as f32 / 1000.0) as usize;
            let fade_out_samples = (self.sample_rate as f32 * 0.01) as usize;
            let samples_before_fade = total_samples.saturating_sub(fade_out_samples);
            
            let mut samples_written = 0usize;
            
            let initial_frames = std::cmp::min(
                self.buffer_frame_count as usize,
                (total_samples - samples_written) / self.channels as usize
            );
            
            if initial_frames > 0 {
                let buffer_ptr = self.render_client.GetBuffer(initial_frames as u32)
                    .map_err(|e| AudioError::PlaybackFailed(format!("获取音频缓冲区失败: {}", e)))?;
                
                if !buffer_ptr.is_null() {
                    let buffer_size = initial_frames * self.channels as usize * (self.bits_per_sample as usize / 8);
                    let mut audio_data = vec![0u8; buffer_size];
                    
                    self.generate_sine_wave_with_fade(
                        &mut audio_data,
                        frequency,
                        initial_frames,
                        channel_mask,
                        volume,
                        samples_written,
                        samples_before_fade,
                        total_samples
                    )?;
                    
                    std::ptr::copy_nonoverlapping(audio_data.as_ptr(), buffer_ptr, audio_data.len());
                    
                    self.render_client.ReleaseBuffer(initial_frames as u32, 0)
                        .map_err(|e| AudioError::PlaybackFailed(format!("释放音频缓冲区失败: {}", e)))?;
                    
                    samples_written += initial_frames * self.channels as usize;
                }
            }
            
            self.audio_client.Start()
                .map_err(|e| AudioError::PlaybackFailed(format!("启动音频播放失败: {}", e)))?;
            
            while samples_written < total_samples {
                WaitForSingleObject(self.event_handle, INFINITE);
                
                let current_padding = self.audio_client.GetCurrentPadding()
                    .map_err(|e| AudioError::PlaybackFailed(format!("获取当前填充失败: {}", e)))?;
                
                let available_frames = self.buffer_frame_count - current_padding;
                
                if available_frames == 0 {
                    continue;
                }
                
                let frames_to_write = std::cmp::min(
                    available_frames as usize,
                    (total_samples - samples_written) / self.channels as usize
                );
                
                if frames_to_write == 0 {
                    break;
                }
                
                let buffer_ptr = self.render_client.GetBuffer(frames_to_write as u32)
                    .map_err(|e| AudioError::PlaybackFailed(format!("获取音频缓冲区失败: {}", e)))?;
                
                if buffer_ptr.is_null() {
                    return Err(AudioError::PlaybackFailed("音频缓冲区指针为空".to_string()).into());
                }
                
                let buffer_size = frames_to_write * self.channels as usize * (self.bits_per_sample as usize / 8);
                let mut audio_data = vec![0u8; buffer_size];
                
                self.generate_sine_wave_with_fade(
                    &mut audio_data,
                    frequency,
                    frames_to_write,
                    channel_mask,
                    volume,
                    samples_written,
                    samples_before_fade,
                    total_samples
                )?;
                
                std::ptr::copy_nonoverlapping(audio_data.as_ptr(), buffer_ptr, audio_data.len());
                
                self.render_client.ReleaseBuffer(frames_to_write as u32, 0)
                    .map_err(|e| AudioError::PlaybackFailed(format!("释放音频缓冲区失败: {}", e)))?;
                
                samples_written += frames_to_write * self.channels as usize;
            }
            
            loop {
                let padding = self.audio_client.GetCurrentPadding()
                    .map_err(|e| AudioError::PlaybackFailed(format!("获取当前填充失败: {}", e)))?;
                
                if padding == 0 {
                    break;
                }
                
                WaitForSingleObject(self.event_handle, INFINITE);
            }
            
            self.audio_client.Stop()
                .map_err(|e| AudioError::PlaybackFailed(format!("停止音频播放失败: {}", e)))?;
        }
        
        Ok(())
    }

    pub fn play_frequency_sweep(&self, start_freq: f32, end_freq: f32, duration_ms: u32, channel_mask: u32, volume: f32) -> Result<()> {
        unsafe {
            let total_frames = (self.sample_rate as f32 * duration_ms as f32 / 1000.0) as usize;
            let fade_out_frames = (self.sample_rate as f32 * 0.01) as usize;
            let frames_before_fade = total_frames.saturating_sub(fade_out_frames);
            
            let _duration = total_frames as f32 / self.sample_rate as f32;
            let _ratio = end_freq / start_freq;
            
            let mut frames_written = 0usize;
            
            let initial_frames = std::cmp::min(
                self.buffer_frame_count as usize,
                total_frames - frames_written
            );
            
            if initial_frames > 0 {
                let buffer_ptr = self.render_client.GetBuffer(initial_frames as u32)
                    .map_err(|e| AudioError::PlaybackFailed(format!("获取音频缓冲区失败: {}", e)))?;
                
                if !buffer_ptr.is_null() {
                    let buffer_size = initial_frames * self.channels as usize * (self.bits_per_sample as usize / 8);
                    let mut audio_data = vec![0u8; buffer_size];
                    
                    self.generate_frequency_sweep_with_fade(
                        &mut audio_data,
                        start_freq,
                        end_freq,
                        initial_frames,
                        total_frames,
                        channel_mask,
                        volume,
                        frames_written,
                        frames_before_fade
                    )?;
                    
                    std::ptr::copy_nonoverlapping(audio_data.as_ptr(), buffer_ptr, audio_data.len());
                    
                    self.render_client.ReleaseBuffer(initial_frames as u32, 0)
                        .map_err(|e| AudioError::PlaybackFailed(format!("释放音频缓冲区失败: {}", e)))?;
                    
                    frames_written += initial_frames;
                }
            }
            
            self.audio_client.Start()
                .map_err(|e| AudioError::PlaybackFailed(format!("启动音频播放失败: {}", e)))?;
            
            while frames_written < total_frames {
                WaitForSingleObject(self.event_handle, INFINITE);
                
                let current_padding = self.audio_client.GetCurrentPadding()
                    .map_err(|e| AudioError::PlaybackFailed(format!("获取当前填充失败: {}", e)))?;
                
                let available_frames = self.buffer_frame_count - current_padding;
                
                if available_frames == 0 {
                    continue;
                }
                
                let frames_to_write = std::cmp::min(
                    available_frames as usize,
                    total_frames - frames_written
                );
                
                if frames_to_write == 0 {
                    break;
                }
                
                let buffer_ptr = self.render_client.GetBuffer(frames_to_write as u32)
                    .map_err(|e| AudioError::PlaybackFailed(format!("获取音频缓冲区失败: {}", e)))?;
                
                if buffer_ptr.is_null() {
                    return Err(AudioError::PlaybackFailed("音频缓冲区指针为空".to_string()).into());
                }
                
                let buffer_size = frames_to_write * self.channels as usize * (self.bits_per_sample as usize / 8);
                let mut audio_data = vec![0u8; buffer_size];
                
                self.generate_frequency_sweep_with_fade(
                    &mut audio_data,
                    start_freq,
                    end_freq,
                    frames_to_write,
                    total_frames,
                    channel_mask,
                    volume,
                    frames_written,
                    frames_before_fade
                )?;
                
                std::ptr::copy_nonoverlapping(audio_data.as_ptr(), buffer_ptr, audio_data.len());
                
                self.render_client.ReleaseBuffer(frames_to_write as u32, 0)
                    .map_err(|e| AudioError::PlaybackFailed(format!("释放音频缓冲区失败: {}", e)))?;
                
                frames_written += frames_to_write;
            }
            
            loop {
                let padding = self.audio_client.GetCurrentPadding()
                    .map_err(|e| AudioError::PlaybackFailed(format!("获取当前填充失败: {}", e)))?;
                
                if padding == 0 {
                    break;
                }
                
                WaitForSingleObject(self.event_handle, INFINITE);
            }
            
            self.audio_client.Stop()
                .map_err(|e| AudioError::PlaybackFailed(format!("停止音频播放失败: {}", e)))?;
        }
        
        Ok(())
    }

    #[allow(clippy::too_many_arguments)]
    fn generate_sine_wave_with_fade(
        &self,
        buffer: &mut [u8],
        frequency: f32,
        sample_count: usize,
        channel_mask: u32,
        volume: f32,
        sample_offset: usize,
        samples_before_fade: usize,
        total_samples: usize,
    ) -> Result<()> {
        if self.is_float {
            self.generate_sine_wave_float_with_fade(buffer, frequency, sample_count, channel_mask, volume, sample_offset, samples_before_fade, total_samples)
        } else {
            self.generate_sine_wave_int_with_fade(buffer, frequency, sample_count, channel_mask, volume, sample_offset, samples_before_fade, total_samples)
        }
    }
    
    #[allow(clippy::too_many_arguments)]
    fn generate_sine_wave_float_with_fade(
        &self,
        buffer: &mut [u8],
        frequency: f32,
        sample_count: usize,
        channel_mask: u32,
        volume: f32,
        sample_offset: usize,
        samples_before_fade: usize,
        total_samples: usize,
    ) -> Result<()> {
        let sample_size = 4usize;
        
        for i in 0..sample_count {
            let sample_index = sample_offset / self.channels as usize + i;
            let sample_value = (sample_index as f32 * 2.0 * PI * frequency / self.sample_rate as f32).sin();
            
            let fade_volume = if sample_index >= samples_before_fade {
                let fade_progress = (sample_index - samples_before_fade) as f32 / (total_samples - samples_before_fade) as f32;
                1.0 - fade_progress
            } else {
                1.0
            };
            
            let amplitude = sample_value * volume * fade_volume;
            
            for channel in 0..self.channels {
                let channel_enabled = (channel_mask >> channel) & 1 == 1;
                let value = if channel_enabled { amplitude } else { 0.0f32 };
                
                let offset = (i * self.channels as usize + channel as usize) * sample_size;
                if offset + 4 <= buffer.len() {
                    buffer[offset..offset + 4].copy_from_slice(&value.to_le_bytes());
                }
            }
        }
        
        Ok(())
    }
    
    #[allow(clippy::too_many_arguments)]
    fn generate_sine_wave_int_with_fade(
        &self,
        buffer: &mut [u8],
        frequency: f32,
        sample_count: usize,
        channel_mask: u32,
        volume: f32,
        sample_offset: usize,
        samples_before_fade: usize,
        total_samples: usize,
    ) -> Result<()> {
        let sample_size = self.bits_per_sample as usize / 8;
        let max_amplitude = 32767.0 * volume;
        
        for i in 0..sample_count {
            let sample_index = sample_offset / self.channels as usize + i;
            let sample_value = (sample_index as f32 * 2.0 * PI * frequency / self.sample_rate as f32).sin();
            
            let fade_volume = if sample_index >= samples_before_fade {
                let fade_progress = (sample_index - samples_before_fade) as f32 / (total_samples - samples_before_fade) as f32;
                1.0 - fade_progress
            } else {
                1.0
            };
            
            let amplitude = (sample_value * max_amplitude * fade_volume) as i16;
            
            for channel in 0..self.channels {
                let channel_enabled = (channel_mask >> channel) & 1 == 1;
                let value = if channel_enabled { amplitude } else { 0 };
                
                let offset = (i * self.channels as usize + channel as usize) * sample_size;
                if offset + 2 <= buffer.len() {
                    buffer[offset..offset + 2].copy_from_slice(&value.to_le_bytes());
                }
            }
        }
        
        Ok(())
    }
    
    #[allow(clippy::too_many_arguments)]
    fn generate_frequency_sweep_with_fade(
        &self,
        buffer: &mut [u8],
        start_freq: f32,
        end_freq: f32,
        sample_count: usize,
        total_samples: usize,
        channel_mask: u32,
        volume: f32,
        sample_offset: usize,
        frames_before_fade: usize,
    ) -> Result<()> {
        if self.is_float {
            self.generate_frequency_sweep_float_with_fade(buffer, start_freq, end_freq, sample_count, total_samples, channel_mask, volume, sample_offset, frames_before_fade)
        } else {
            self.generate_frequency_sweep_int_with_fade(buffer, start_freq, end_freq, sample_count, total_samples, channel_mask, volume, sample_offset, frames_before_fade)
        }
    }
    
    #[allow(clippy::too_many_arguments)]
    fn generate_frequency_sweep_float_with_fade(
        &self,
        buffer: &mut [u8],
        start_freq: f32,
        end_freq: f32,
        sample_count: usize,
        total_samples: usize,
        channel_mask: u32,
        volume: f32,
        sample_offset: usize,
        frames_before_fade: usize,
    ) -> Result<()> {
        let sample_size = 4usize;
        let ratio = end_freq / start_freq;
        let duration = total_samples as f32 / self.sample_rate as f32;
        
        for i in 0..sample_count {
            let sample_index = sample_offset + i;
            let t = sample_index as f32 / total_samples as f32;
            
            let phase = 2.0 * PI * start_freq * duration / ratio.ln() * (ratio.powf(t) - 1.0);
            
            let sample_value = phase.sin();
            
            let fade_volume = if sample_index >= frames_before_fade {
                let fade_progress = (sample_index - frames_before_fade) as f32 / (total_samples - frames_before_fade) as f32;
                1.0 - fade_progress
            } else {
                1.0
            };
            
            let amplitude = sample_value * volume * fade_volume;
            
            for channel in 0..self.channels {
                let channel_enabled = (channel_mask >> channel) & 1 == 1;
                let value = if channel_enabled { amplitude } else { 0.0f32 };
                
                let offset = (i * self.channels as usize + channel as usize) * sample_size;
                if offset + 4 <= buffer.len() {
                    buffer[offset..offset + 4].copy_from_slice(&value.to_le_bytes());
                }
            }
        }
        
        Ok(())
    }
    
    #[allow(clippy::too_many_arguments)]
    fn generate_frequency_sweep_int_with_fade(
        &self,
        buffer: &mut [u8],
        start_freq: f32,
        end_freq: f32,
        sample_count: usize,
        total_samples: usize,
        channel_mask: u32,
        volume: f32,
        sample_offset: usize,
        frames_before_fade: usize,
    ) -> Result<()> {
        let sample_size = self.bits_per_sample as usize / 8;
        let max_amplitude = 32767.0 * volume;
        let ratio = end_freq / start_freq;
        let duration = total_samples as f32 / self.sample_rate as f32;
        
        for i in 0..sample_count {
            let sample_index = sample_offset + i;
            let t = sample_index as f32 / total_samples as f32;
            
            let phase = 2.0 * PI * start_freq * duration / ratio.ln() * (ratio.powf(t) - 1.0);
            
            let sample_value = phase.sin();
            
            let fade_volume = if sample_index >= frames_before_fade {
                let fade_progress = (sample_index - frames_before_fade) as f32 / (total_samples - frames_before_fade) as f32;
                1.0 - fade_progress
            } else {
                1.0
            };
            
            let amplitude = (sample_value * max_amplitude * fade_volume) as i16;
            
            for channel in 0..self.channels {
                let channel_enabled = (channel_mask >> channel) & 1 == 1;
                let value = if channel_enabled { amplitude } else { 0 };
                
                let offset = (i * self.channels as usize + channel as usize) * sample_size;
                if offset + 2 <= buffer.len() {
                    buffer[offset..offset + 2].copy_from_slice(&value.to_le_bytes());
                }
            }
        }
        
        Ok(())
    }
}

impl Drop for AudioPlayback {
    fn drop(&mut self) {
        unsafe {
            let _ = self.audio_client.Stop();
            let _ = CloseHandle(self.event_handle);
        }
    }
}
