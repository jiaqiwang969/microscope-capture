# 项目结构

```
microscope-capture/
├── src/
│   ├── main.rs                      # 单摄像头主程序（优化版）
│   └── bin/
│       ├── dual_camera.rs           # 双摄像头主程序（优化版）
│       └── performance_profiler.rs  # 实时性能分析工具
│
├── vendor/
│   └── nokhwa/                      # 修改后的 nokhwa（修复 AVFoundation 后端）
│       └── src/backends/capture/
│           └── avfoundation.rs:282  # 修复：总是返回最新帧
│
├── docs/
│   ├── OPTIMIZATION_REPORT.md       # 完整优化报告
│   ├── PROJECT_STRUCTURE.md         # 本文件
│   └── benchmarks/
│       ├── yuyv_benchmark.rs        # YUYV 解码性能基准测试
│       └── latency_test.rs          # 延迟诊断工具
│
├── Cargo.toml                       # 依赖配置（包含 nokhwa patch）
└── README.md                        # 快速开始指南

photos/                              # 拍照保存目录（自动创建）
```

## 核心文件说明

### src/main.rs
单摄像头版本，包含：
- 优化的 YUYV→RGBA 解码（0.91ms/帧）
- CallbackCamera 后台采集
- 自动格式检测（YUYV 用优化路径，其他格式回退 nokhwa）

### src/bin/dual_camera.rs
双摄像头版本，功能同上，支持：
- 左右并排显示
- 独立拍照（0/1 键）
- 同时拍照（空格键）

### src/bin/performance_profiler.rs
实时性能分析工具，输出：
- 各环节耗时分解（等待/读取/解码）
- 瓶颈识别
- CPU 占用估算
- 优化建议

### vendor/nokhwa/
修改后的 nokhwa 库，关键修复：
```rust
// avfoundation.rs:282
fn frame(&mut self) -> Result<Buffer, NokhwaError> {
    // 总是返回最新帧（而非最老帧）
    let mut latest = self.frame_buffer_receiver.recv()?;
    for next in self.frame_buffer_receiver.try_iter() {
        latest = next;
    }
    Ok(Buffer::new(cfmt.resolution(), latest.0.as_slice(), cfmt.format()))
}
```

### Cargo.toml
关键配置：
```toml
[patch.crates-io]
nokhwa = { path = "vendor/nokhwa" }  # 使用修改后的版本
```

## 运行方式

```bash
# 单摄像头
cargo run --release

# 双摄像头
cargo run --release --bin dual_camera

# 性能分析
cargo run --release --bin performance_profiler

# 基准测试
cd docs/benchmarks
cargo run --release --bin yuyv_benchmark
cargo run --release --bin latency_test
```

## 性能指标

| 指标 | 优化前 | 优化后 |
|------|--------|--------|
| YUYV 解码 | 363ms | 0.91ms |
| CPU 占用 | 112% | 7.4% |
| 实际帧率 | 1.4fps | 30fps |
| 延迟感知 | 明显 | 无 |

## 优化技术

1. **绕过低效解码**：直接访问 `frame.buffer()`
2. **SIMD 友好算法**：整数运算 + 位移
3. **架构解耦**：采集线程 + 渲染线程
4. **修复后端**：nokhwa AVFoundation 总是返回最新帧

## 进一步优化方向

1. GPU Shader 解码（< 0.1ms）
2. 零拷贝纹理上传
3. 多线程并行解码（双摄）
4. 自适应帧率
5. 硬件 MJPEG 解码

详见 `docs/OPTIMIZATION_REPORT.md`
