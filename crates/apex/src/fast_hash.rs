//! 轻量确定性哈希器，用于高频内部索引表（UI 节点表、布局映射等）。
//!
//! 这些表的键都是 `NodeId` / `taffy::NodeId` 这类单调分配的整数句柄，
//! 查找频率高（每帧数千次）但不需要抗碰撞强度。默认 `SipHash` 每次查找都要
//! 处理多轮分组，实测是同步阶段的可观开销；这里采用 FxHash 风格的
//! 旋转异或 + 乘法混合，吞吐高出数倍且完全确定（无随机种子，跨进程可复现）。

use std::collections::{HashMap, HashSet};
use std::hash::{BuildHasherDefault, Hasher};

/// FxHash 风格乘法常量（2^64 / 黄金比例取整）。
const SEED: u64 = 0x517c_c1b7_2722_0a95;

/// 非加密快速哈希器；只用于框架内部受控键空间。
#[derive(Default)]
pub(crate) struct FastHasher(u64);

impl FastHasher {
    #[inline]
    fn add(&mut self, word: u64) {
        self.0 = (self.0.rotate_left(5) ^ word).wrapping_mul(SEED);
    }
}

impl Hasher for FastHasher {
    #[inline]
    fn write(&mut self, bytes: &[u8]) {
        for &byte in bytes {
            self.add(u64::from(byte));
        }
    }

    #[inline]
    fn write_u8(&mut self, value: u8) {
        self.add(u64::from(value));
    }

    #[inline]
    fn write_u16(&mut self, value: u16) {
        self.add(u64::from(value));
    }

    #[inline]
    fn write_u32(&mut self, value: u32) {
        self.add(u64::from(value));
    }

    #[inline]
    fn write_u64(&mut self, value: u64) {
        self.add(value);
    }

    #[inline]
    fn write_usize(&mut self, value: usize) {
        self.add(value as u64);
    }

    #[inline]
    fn write_i16(&mut self, value: i16) {
        self.add(value as u16 as u64);
    }

    #[inline]
    fn write_i32(&mut self, value: i32) {
        self.add(value as u32 as u64);
    }

    #[inline]
    fn write_i64(&mut self, value: i64) {
        self.add(value as u64);
    }

    #[inline]
    fn finish(&self) -> u64 {
        self.0
    }
}

/// 内部快速表的构造器类型。
pub(crate) type FastBuild = BuildHasherDefault<FastHasher>;

/// 内部快速哈希表。
pub(crate) type FastMap<K, V> = HashMap<K, V, FastBuild>;

/// 内部快速哈希集合。
pub(crate) type FastSet<K> = HashSet<K, FastBuild>;
