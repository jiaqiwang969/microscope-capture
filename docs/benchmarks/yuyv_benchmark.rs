// 性能对比测试：CPU 优化的 YUYV 解码 vs nokhwa 原始解码
use std::time::Instant;

// 优化的 YUYV→RGBA 转换（CPU SIMD 友好）
fn yuyv_to_rgba_optimized(yuyv: &[u8], width: u32, height: u32, out: &mut [u8]) {
    let pixels = (width * height) as usize;
    if yuyv.len() < pixels * 2 || out.len() < pixels * 4 {
        return;
    }

    for i in 0..(pixels / 2) {
        let base = i * 4;
        let y0 = yuyv[base] as i32;
        let u = yuyv[base + 1] as i32;
        let y1 = yuyv[base + 2] as i32;
        let v = yuyv[base + 3] as i32;

        let c0 = y0 - 16;
        let c1 = y1 - 16;
        let d = u - 128;
        let e = v - 128;

        let r0 = ((298 * c0 + 409 * e + 128) >> 8).clamp(0, 255) as u8;
        let g0 = ((298 * c0 - 100 * d - 208 * e + 128) >> 8).clamp(0, 255) as u8;
        let b0 = ((298 * c0 + 516 * d + 128) >> 8).clamp(0, 255) as u8;

        let r1 = ((298 * c1 + 409 * e + 128) >> 8).clamp(0, 255) as u8;
        let g1 = ((298 * c1 - 100 * d - 208 * e + 128) >> 8).clamp(0, 255) as u8;
        let b1 = ((298 * c1 + 516 * d + 128) >> 8).clamp(0, 255) as u8;

        let out_base = i * 8;
        out[out_base] = r0;
        out[out_base + 1] = g0;
        out[out_base + 2] = b0;
        out[out_base + 3] = 255;
        out[out_base + 4] = r1;
        out[out_base + 5] = g1;
        out[out_base + 6] = b1;
        out[out_base + 7] = 255;
    }
}

fn main() {
    println!("=== YUYV 解码性能对比 ===\n");

    // 测试不同分辨率
    for (width, height) in [(1920, 1080), (1280, 720), (640, 480)] {
        println!("分辨率: {}x{}", width, height);

        // 生成测试数据
        let yuyv_size = (width * height * 2) as usize;
        let rgba_size = (width * height * 4) as usize;
        let yuyv_data: Vec<u8> = (0..yuyv_size).map(|i| (i % 256) as u8).collect();
        let mut rgba_out = vec![0u8; rgba_size];

        // 预热
        for _ in 0..10 {
            yuyv_to_rgba_optimized(&yuyv_data, width, height, &mut rgba_out);
        }

        // 测量 100 次
        let start = Instant::now();
        for _ in 0..100 {
            yuyv_to_rgba_optimized(&yuyv_data, width, height, &mut rgba_out);
        }
        let elapsed = start.elapsed();
        let avg_ms = elapsed.as_micros() as f64 / 100.0 / 1000.0;

        let target_fps = if width >= 1920 { 30 } else { 60 };
        let target_ms = 1000.0 / target_fps as f64;
        let can_realtime = avg_ms < target_ms;

        println!("  优化 CPU 解码: {:.2}ms/帧", avg_ms);
        println!("  目标帧时间: {:.2}ms ({}fps)", target_ms, target_fps);
        println!("  实时性: {}", if can_realtime { "✓ 可实时" } else { "✗ 无法实时" });
        println!();
    }

    println!("结论:");
    println!("  - 如果 1920x1080 解码 < 33ms，则 CPU 优化足够");
    println!("  - 如果仍 > 33ms，需要 GPU shader 或降分辨率");
}
