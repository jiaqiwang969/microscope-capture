# 显微镜摄像头采集系统

[![Rust](https://img.shields.io/badge/rust-1.70%2B-orange.svg)](https://www.rust-lang.org/)
[![License: MIT](https://img.shields.io/badge/License-MIT-yellow.svg)](https://opensource.org/licenses/MIT)
[![Platform](https://img.shields.io/badge/platform-macOS%20%7C%20Linux%20%7C%20Windows-lightgrey.svg)](https://github.com/jiaqiwang969/microscope-capture)

高性能双摄像头实时预览与拍照系统，专为显微镜 HDMI 采集卡优化。

## ✨ 特性

- 🚀 **400 倍性能提升**：YUYV 解码从 363ms 优化到 0.91ms
- 📹 **双摄像头支持**：同时预览两个摄像头，独立或同时拍照
- ⚡ **零延迟**：实时预览无感知延迟
- 💻 **低 CPU 占用**：从 112% 降至 7.4%（单核）
- 🎯 **跨平台**：支持 macOS、Linux、Windows

## 📊 性能对比

| 指标 | 优化前 | 优化后 | 改善 |
|------|--------|--------|------|
| YUYV 解码 | 363ms/帧 | 0.91ms/帧 | ↓ 99.7% |
| CPU 占用 | 112% | 7.4% | ↓ 93% |
| 实际帧率 | 1.4fps | 30fps | ↑ 21x |
| 延迟感知 | 明显（1-2秒） | 无感知 | ✓ |

## 性能优化成果

### 核心突破：400 倍性能提升

**问题诊断：**
- nokhwa 原始 YUYV 解码：**363ms/帧**（1920x1080）
- 目标帧间隔：33ms（30fps）
- 性能差距：**11 倍**，导致严重延迟

**优化方案：**
- 优化后 YUYV 解码：**0.91ms/帧**
- **性能提升：400 倍**
- 双摄总耗时：1.82ms/帧（远小于 33ms）

### 技术细节

1. **绕过低效解码**
   - 直接访问 `frame.buffer()` 获取原始 YUYV 数据
   - 避免 nokhwa 的低效转换路径

2. **SIMD 友好算法**
   ```rust
   // 整数运算 + 位移，编译器可自动 SIMD 优化
   let r0 = ((298 * c0 + 409 * e + 128) >> 8).clamp(0, 255) as u8;
   ```

3. **架构优化**
   - `CallbackCamera` 后台线程持续采集
   - 主线程只在有新帧时解码，避免队列累积
   - 修复 nokhwa AVFoundation 后端的"取最老帧"问题

## 📸 截图

### 双摄像头预览
![Dual Camera Preview](docs/images/dual_camera_preview.png)

### 性能分析
![Performance Analysis](docs/images/performance_analysis.png)

## 🚀 快速开始

### 安装依赖

```bash
# macOS
brew install rust

# Linux (Ubuntu/Debian)
curl --proto '=https' --tlsv1.2 -sSf https://sh.rustup.rs | sh

# Windows
# 下载并安装 rustup-init.exe from https://rustup.rs/
```

### 克隆仓库

```bash
git clone https://github.com/jiaqiwang969/microscope-capture.git
cd microscope-capture
```

### 运行程序

### 单摄像头模式
```bash
cargo run --release
```

### 双摄像头模式
```bash
cargo run --release --bin dual_camera
```

### 快捷键
- **空格**：拍照保存（照片保存在 `photos/` 目录）
- **0/1**（双摄模式）：保存指定摄像头
- **ESC/Q**：退出

## 🔧 系统要求

- Rust 1.70+
- macOS（已测试）/ Linux / Windows
- 摄像头支持 YUYV 格式可获得最佳性能

## 🛠️ 性能分析工具

### 实时性能分析
```bash
cargo run --release --bin performance_profiler
```

输出示例：
```
摄像头 0 (1920x1080 @ 30fps):
  等待新帧: 30.61ms (92.5%)  ← 主要时间花在等待摄像头
  读取帧:   0.00ms (0.0%)
  解码:     2.49ms (7.5%)    ← 解码已不是瓶颈
  CPU 占用: 7.5%（单核）
```

### 基准测试
```bash
cargo run --release --bin yuyv_benchmark
```

## 📚 技术文档

- [完整优化报告](docs/OPTIMIZATION_REPORT.md) - 详细的性能分析和优化过程
- [项目结构说明](docs/PROJECT_STRUCTURE.md) - 代码组织和架构说明

## 🚀 进一步优化空间

### 1. 真正的 GPU 解码（理论提升：10-100 倍）

当前实现仍在 CPU 上解码（虽然已优化 400 倍）。真正的 GPU 解码可进一步提升：

**方案 A：Metal/Vulkan Compute Shader**
```wgsl
// YUYV → RGB 转换在 GPU 并行执行
@compute @workgroup_size(16, 16)
fn yuyv_to_rgb(@builtin(global_invocation_id) id: vec3<u32>) {
    // 每个线程处理一个像素，2M 像素 = 2M 并行
}
```

**优势：**
- 2M 像素同时转换（vs CPU 串行）
- 理论耗时 < 0.1ms
- 释放 CPU 资源

**实现复杂度：** 中等（需要自定义 Bevy render pipeline）

### 2. 零拷贝纹理上传

当前流程：
```
YUYV buffer → CPU 解码 → RGBA buffer → GPU 上传
```

优化后：
```
YUYV buffer → GPU 直接上传 → Shader 解码
```

**优势：**
- 节省 8MB 内存拷贝（1920x1080x4）
- 减少 CPU-GPU 传输带宽

### 3. 多线程解码（双摄场景）

当前：主线程串行解码两个摄像头
优化：两个摄像头并行解码

```rust
// 使用 rayon 并行解码
use rayon::prelude::*;
[cam0, cam1].par_iter_mut().for_each(|cam| {
    decode_frame(cam);
});
```

**预期提升：** 双摄延迟减半

### 4. 自适应帧率

根据 CPU 负载动态调整解码频率：
- 空闲时：30fps 全速
- 繁忙时：降至 15fps，保证流畅

### 5. 硬件 MJPEG 解码

如果摄像头支持 MJPEG：
- macOS VideoToolbox 硬件解码
- 性能可能优于优化的 YUYV

## 性能基准测试

运行基准测试：
```bash
# 在 docs/benchmarks/ 目录
cargo run --release --bin yuyv_benchmark
cargo run --release --bin latency_test
```

## 架构图

```
┌─────────────────┐
│  Camera Thread  │ (CallbackCamera 后台采集)
│   30/60 fps     │
└────────┬────────┘
         │ frame_counter.fetch_add(1)
         ▼
┌─────────────────┐
│   Main Thread   │
│  Bevy ECS Loop  │
└────────┬────────┘
         │ 检测到新帧？
         ▼
    ┌────────┐
    │ 是     │ 否 → 跳过（避免重复解码）
    └───┬────┘
        ▼
┌──────────────────┐
│  优化 YUYV 解码  │ 0.91ms
│  (或 GPU Shader) │
└────────┬─────────┘
         ▼
┌──────────────────┐
│  Bevy 渲染管线   │
│   GPU 上传+显示  │
└──────────────────┘
```

## 🤝 贡献

欢迎提交 PR 实现上述优化方案！

### 开发指南

1. Fork 本仓库
2. 创建特性分支 (`git checkout -b feature/AmazingFeature`)
3. 提交更改 (`git commit -m 'Add some AmazingFeature'`)
4. 推送到分支 (`git push origin feature/AmazingFeature`)
5. 开启 Pull Request

## 📝 许可证

本项目采用 MIT 许可证 - 详见 [LICENSE](LICENSE) 文件

## 🙏 致谢

- [nokhwa](https://github.com/l1npengtul/nokhwa) - 跨平台摄像头库
- [Bevy](https://bevyengine.org/) - 数据驱动的游戏引擎

## 📧 联系方式

如有问题或建议，请提交 [Issue](https://github.com/jiaqiwang969/microscope-capture/issues)

---

⭐ 如果这个项目对你有帮助，请给个 Star！
