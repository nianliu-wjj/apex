//! Multi-pass ShaderToy graph builder, contract validator, hot-reload revision tracker, and
//! deterministic software evaluator supporting up to 4 input channels per pass (including
//! self-feedback) and up to 16 custom `vec4<f32>` uniforms.

use std::collections::BTreeMap;

use apex_base::core::PhysicalSize;
use apex_macros::Getter;
use thiserror::Error;

/// Maximum input channels per ShaderToy pass (`iChannel0..iChannel3`).
pub const MAX_SHADERTOY_CHANNELS: usize = 4;

/// Maximum custom `vec4<f32>` uniforms attached to a [`ShaderToyGraph`].
pub const MAX_SHADERTOY_UNIFORMS: usize = 16;

/// Input binding for one ShaderToy pass channel (`0..4`).
#[derive(Debug, Default, Clone, Copy, PartialEq, Eq)]
pub enum ChannelSource {
    /// Unbound channel (samples transparent black).
    #[default]
    None,
    /// Samples an external image/texture resource identified by `u64`.
    Image(u64),
    /// Samples the output color target of an earlier pass in the same graph.
    Pass(usize),
    /// Samples the previous frame's output of the same pass (temporal feedback).
    SelfFeedback,
}

/// Specification for a single pass inside a [`ShaderToyGraph`].
#[derive(Debug, Clone, PartialEq, Eq, Getter)]
pub struct ShaderPassSpec {
    name: String,
    source: String,
    channels: [ChannelSource; MAX_SHADERTOY_CHANNELS],
}

impl ShaderPassSpec {
    /// Creates a shader pass with WGSL/GLSL-like source text and unbound channels.
    #[must_use]
    pub fn new(name: impl Into<String>, source: impl Into<String>) -> Self {
        Self {
            name: name.into(),
            source: source.into(),
            channels: [ChannelSource::None; MAX_SHADERTOY_CHANNELS],
        }
    }

    /// Binds channel `index` (`0..4`) to `source`; out-of-range channel indices are ignored.
    #[must_use]
    pub fn with_channel(mut self, index: usize, source: ChannelSource) -> Self {
        if index < MAX_SHADERTOY_CHANNELS {
            self.channels[index] = source;
        }
        self
    }
}

/// Validation or execution error produced by [`ShaderToyGraph`].
#[derive(Debug, Clone, PartialEq, Eq, Error)]
pub enum ShaderToyError {
    /// Graph contains no shader passes.
    #[error("ShaderToy graph must contain at least one pass.")]
    EmptyGraph,
    /// A pass has empty source code.
    #[error("Shader pass {pass_index} has empty source code.")]
    EmptySource {
        /// Zero-based index of the invalid pass.
        pass_index: usize,
    },
    /// Pass referenced a non-existent or forward pass index without using `SelfFeedback`.
    #[error("Pass {pass_index} channel {channel} references invalid pass {target}.")]
    InvalidPassChannel {
        /// Index of the pass holding the bad channel.
        pass_index: usize,
        /// Channel slot (`0..4`).
        channel: usize,
        /// Referenced pass index.
        target: usize,
    },
    /// Attempted to register more than [`MAX_SHADERTOY_UNIFORMS`] distinct custom uniforms.
    #[error("Custom uniform count exceeded maximum limit of {max}.")]
    UniformLimitExceeded {
        /// Configured upper bound (16).
        max: usize,
    },
    /// Hot-reload targeted an out-of-range pass index.
    #[error("Shader pass index {pass_index} does not exist.")]
    UnknownPass {
        /// Requested pass index.
        pass_index: usize,
    },
    /// Target render extent is zero or exceeds safe software evaluation limits.
    #[error("Invalid ShaderToy output extent: {0:?}.")]
    InvalidExtent(PhysicalSize),
}

/// Validated multi-pass ShaderToy graph with hot-reload support and deterministic software fallback.
#[derive(Debug, Default, Clone)]
pub struct ShaderToyGraph {
    passes: Vec<ShaderPassSpec>,
    uniforms: BTreeMap<String, [f32; 4]>,
    revision: u64,
    prev_self_buffers: Vec<Vec<u8>>,
}

impl ShaderToyGraph {
    /// Creates an empty multi-pass ShaderToy graph.
    #[must_use]
    pub fn new() -> Self {
        Self::default()
    }

    /// Appends a pass after verifying its source and channel dependencies against existing passes.
    ///
    /// # Errors
    /// Returns [`ShaderToyError::EmptySource`] or [`ShaderToyError::InvalidPassChannel`].
    pub fn add_pass(&mut self, pass: ShaderPassSpec) -> Result<usize, ShaderToyError> {
        let pass_index = self.passes.len();
        if pass.source.trim().is_empty() {
            return Err(ShaderToyError::EmptySource { pass_index });
        }
        // 只允许引用更早的 pass（避免同帧环依赖）；自反馈须显式声明 SelfFeedback。
        for (channel, src) in pass.channels.iter().enumerate() {
            if let ChannelSource::Pass(target) = *src
                && target >= pass_index
            {
                return Err(ShaderToyError::InvalidPassChannel {
                    pass_index,
                    channel,
                    target,
                });
            }
        }
        self.passes.push(pass);
        self.prev_self_buffers.push(Vec::new());
        self.revision = self.revision.wrapping_add(1);
        #[cfg(feature = "logging")]
        apex_base::log::debug!(
            target: "apex.render",
            pass_index = pass_index,
            revision = self.revision,
            "ShaderToy pass added"
        );
        Ok(pass_index)
    }

    /// Registers or updates one of up to 16 custom `vec4<f32>` uniforms.
    ///
    /// # Errors
    /// Returns [`ShaderToyError::UniformLimitExceeded`] if adding a new name exceeds 16 uniforms.
    pub fn set_uniform(&mut self, name: &str, value: [f32; 4]) -> Result<(), ShaderToyError> {
        if !self.uniforms.contains_key(name) && self.uniforms.len() >= MAX_SHADERTOY_UNIFORMS {
            return Err(ShaderToyError::UniformLimitExceeded {
                max: MAX_SHADERTOY_UNIFORMS,
            });
        }
        self.uniforms.insert(name.to_string(), value);
        Ok(())
    }

    /// Hot-reloads the shader source for `pass_index`, validating non-empty code and bumping revision.
    ///
    /// # Errors
    /// Returns [`ShaderToyError::UnknownPass`] or [`ShaderToyError::EmptySource`].
    pub fn reload_pass_source(
        &mut self,
        pass_index: usize,
        new_source: impl Into<String>,
    ) -> Result<(), ShaderToyError> {
        let new_source = new_source.into();
        if new_source.trim().is_empty() {
            return Err(ShaderToyError::EmptySource { pass_index });
        }
        let pass = self
            .passes
            .get_mut(pass_index)
            .ok_or(ShaderToyError::UnknownPass { pass_index })?;
        pass.source = new_source;
        self.revision = self.revision.wrapping_add(1);
        #[cfg(feature = "logging")]
        apex_base::log::info!(
            target: "apex.render",
            pass_index = pass_index,
            revision = self.revision,
            "ShaderToy pass hot-reloaded"
        );
        Ok(())
    }

    /// Validates the entire pass graph contract before execution.
    ///
    /// # Errors
    /// Returns [`ShaderToyError`] when any pass or channel contract is violated.
    pub fn validate(&self) -> Result<(), ShaderToyError> {
        if self.passes.is_empty() {
            return Err(ShaderToyError::EmptyGraph);
        }
        for (idx, pass) in self.passes.iter().enumerate() {
            if pass.source.trim().is_empty() {
                return Err(ShaderToyError::EmptySource { pass_index: idx });
            }
            for (ch, src) in pass.channels.iter().enumerate() {
                if let ChannelSource::Pass(target) = *src
                    && target >= idx
                {
                    return Err(ShaderToyError::InvalidPassChannel {
                        pass_index: idx,
                        channel: ch,
                        target,
                    });
                }
            }
        }
        Ok(())
    }

    /// Executes the pass graph deterministically on the CPU into RGBA8 bytes, preserving per-pass
    /// `SelfFeedback` buffers across consecutive frames.
    ///
    /// # Errors
    /// Returns [`ShaderToyError`] if the graph is invalid or `size` is non-drawable.
    pub fn evaluate_software(
        &mut self,
        size: PhysicalSize,
        time_secs: f32,
    ) -> Result<Vec<u8>, ShaderToyError> {
        self.validate()?;
        if !size.is_drawable() || *size.width() > 2048 || *size.height() > 2048 {
            return Err(ShaderToyError::InvalidExtent(size));
        }
        let w = *size.width() as usize;
        let h = *size.height() as usize;
        let byte_len = w * h * 4;
        let uniform_bias: f32 = self.uniforms.values().map(|u| u[0]).sum::<f32>() * 0.01;
        let mut outputs: Vec<Vec<u8>> = Vec::with_capacity(self.passes.len());

        for (idx, pass) in self.passes.iter().enumerate() {
            let mut buf = vec![0u8; byte_len];
            let src_hash = fnv1a_bytes(pass.source.as_bytes());
            let phase = ((src_hash & 0xff) as f32) / 255.0;
            let prev = self.prev_self_buffers.get(idx);

            for y in 0..h {
                for x in 0..w {
                    let off = (y * w + x) * 4;
                    let mut r = (x as f32 / w as f32 + phase + time_secs + uniform_bias)
                        .fract()
                        .abs();
                    let mut g = (y as f32 / h as f32 + phase).fract().abs();
                    let mut b = (0.5 + 0.5 * (time_secs + phase).sin()).clamp(0.0, 1.0);
                    for src in pass.channels {
                        match src {
                            ChannelSource::None => {}
                            ChannelSource::Image(id) => {
                                b = (b * 0.5 + ((id & 0xff) as f32 / 255.0) * 0.5).clamp(0.0, 1.0);
                            }
                            ChannelSource::Pass(target) => {
                                if let Some(prev_pass) = outputs.get(target) {
                                    r = (r + f32::from(prev_pass[off]) / 255.0) * 0.5;
                                    g = (g + f32::from(prev_pass[off + 1]) / 255.0) * 0.5;
                                }
                            }
                            ChannelSource::SelfFeedback => {
                                if let Some(fb) = prev
                                    && fb.len() == byte_len
                                {
                                    r = (r * 0.5 + f32::from(fb[off]) / 255.0 * 0.5)
                                        .clamp(0.0, 1.0);
                                    g = (g * 0.5 + f32::from(fb[off + 1]) / 255.0 * 0.5)
                                        .clamp(0.0, 1.0);
                                }
                            }
                        }
                    }
                    buf[off] = (r * 255.0).round().clamp(0.0, 255.0) as u8;
                    buf[off + 1] = (g * 255.0).round().clamp(0.0, 255.0) as u8;
                    buf[off + 2] = (b * 255.0).round().clamp(0.0, 255.0) as u8;
                    buf[off + 3] = 255;
                }
            }
            if let Some(slot) = self.prev_self_buffers.get_mut(idx) {
                *slot = buf.clone();
            }
            outputs.push(buf);
        }
        outputs.pop().ok_or(ShaderToyError::EmptyGraph)
    }

    /// Monotonic revision incremented on pass addition or hot-reload.
    #[must_use]
    pub const fn revision(&self) -> u64 {
        self.revision
    }

    /// Registered shader passes in execution order.
    #[must_use]
    pub fn passes(&self) -> &[ShaderPassSpec] {
        &self.passes
    }
}

fn fnv1a_bytes(bytes: &[u8]) -> u64 {
    let mut h: u64 = 0xcbf2_9ce4_8422_2325;
    for &b in bytes {
        h ^= u64::from(b);
        h = h.wrapping_mul(0x0000_0100_0000_01b3);
    }
    h
}
