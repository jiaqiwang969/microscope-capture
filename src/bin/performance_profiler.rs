// 性能分析工具：实时监控各环节耗时，识别瓶颈
use nokhwa::CallbackCamera;
use nokhwa::Camera;
use nokhwa::pixel_format::RgbAFormat;
use nokhwa::utils::{CameraIndex, FrameFormat, RequestedFormat, RequestedFormatType};
use std::sync::{
    atomic::{AtomicU64, Ordering},
    Arc,
};
use std::time::Instant;

fn yuyv_to_rgba(yuyv: &[u8], width: u32, height: u32, out: &mut [u8]) {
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
    println!("=== 实时性能分析工具 ===\n");

    for cam_idx in [0, 1] {
        println!("摄像头 {cam_idx}:");
        println!("{}", "=".repeat(60));

        let requested = RequestedFormat::new::<RgbAFormat>(RequestedFormatType::AbsoluteHighestResolution);
        let raw_cam = match Camera::new(CameraIndex::Index(cam_idx), requested) {
            Ok(c) => c,
            Err(e) => {
                println!("  ✗ 无法打开: {e}\n");
                continue;
            }
        };

        let width = raw_cam.resolution().width();
        let height = raw_cam.resolution().height();
        let format = raw_cam.camera_format().format();
        let fps = raw_cam.camera_format().frame_rate();

        println!("  分辨率: {}x{}", width, height);
        println!("  格式: {:?} @ {}fps", format, fps);

        let counter = Arc::new(AtomicU64::new(0));
        let counter_cb = counter.clone();
        let mut cam = CallbackCamera::with_custom(raw_cam, move |_buf| {
            counter_cb.fetch_add(1, Ordering::Relaxed);
        });

        if let Err(e) = cam.open_stream() {
            println!("  ✗ 无法打开流: {e}\n");
            continue;
        }

        println!("\n  分析 100 帧的各环节耗时...");
        std::thread::sleep(std::time::Duration::from_millis(500));

        let mut timings = Vec::new();

        for i in 0..100 {
            let start_count = counter.load(Ordering::Relaxed);
            let wait_start = Instant::now();

            // 1. 等待新帧
            while counter.load(Ordering::Relaxed) == start_count {
                std::thread::sleep(std::time::Duration::from_micros(100));
            }
            let wait_time = wait_start.elapsed().as_micros() as f64 / 1000.0;

            // 2. 读取帧
            let read_start = Instant::now();
            let frame = match cam.last_frame() {
                Ok(f) => f,
                Err(_) => continue,
            };
            let read_time = read_start.elapsed().as_micros() as f64 / 1000.0;

            // 3. 解码
            let decode_start = Instant::now();
            let mut buffer = vec![0u8; (width * height * 4) as usize];
            if format == FrameFormat::YUYV {
                yuyv_to_rgba(frame.buffer(), width, height, &mut buffer);
            } else {
                let _ = frame.decode_image_to_buffer::<RgbAFormat>(&mut buffer);
            }
            let decode_time = decode_start.elapsed().as_micros() as f64 / 1000.0;

            timings.push((wait_time, read_time, decode_time));

            if (i + 1) % 20 == 0 {
                print!(".");
                std::io::Write::flush(&mut std::io::stdout()).unwrap();
            }
        }

        println!("\n");

        // 统计
        let avg_wait = timings.iter().map(|t| t.0).sum::<f64>() / timings.len() as f64;
        let avg_read = timings.iter().map(|t| t.1).sum::<f64>() / timings.len() as f64;
        let avg_decode = timings.iter().map(|t| t.2).sum::<f64>() / timings.len() as f64;
        let avg_total = avg_wait + avg_read + avg_decode;

        let target_frame_time = 1000.0 / fps as f64;

        println!("  各环节平均耗时:");
        println!("    等待新帧: {:.2}ms ({:.1}%)", avg_wait, avg_wait / avg_total * 100.0);
        println!("    读取帧:   {:.2}ms ({:.1}%)", avg_read, avg_read / avg_total * 100.0);
        println!("    解码:     {:.2}ms ({:.1}%)", avg_decode, avg_decode / avg_total * 100.0);
        println!("    总计:     {:.2}ms", avg_total);
        println!("\n  目标帧时间: {:.2}ms ({}fps)", target_frame_time, fps);

        // 瓶颈分析
        println!("\n  瓶颈分析:");
        if avg_decode > target_frame_time * 0.5 {
            println!("    ⚠️  解码占比过高 ({:.1}%)，建议：", avg_decode / avg_total * 100.0);
            println!("       - 实现 GPU shader 解码");
            println!("       - 或降低分辨率");
        } else if avg_wait > target_frame_time * 0.8 {
            println!("    ⚠️  等待时间过长，可能是：");
            println!("       - 摄像头实际帧率低于标称值");
            println!("       - USB 带宽不足");
        } else if avg_read > 5.0 {
            println!("    ⚠️  读取帧耗时过长，可能是：");
            println!("       - 内存拷贝开销大");
            println!("       - 建议实现零拷贝");
        } else {
            println!("    ✓ 性能良好，无明显瓶颈");
            println!("    进一步优化方向：");
            println!("       - GPU 解码可降低 CPU 占用");
            println!("       - 多线程解码（双摄场景）");
        }

        // CPU 占用估算
        let cpu_usage = (avg_decode / target_frame_time) * 100.0;
        println!("\n  CPU 占用估算: {:.1}%（单核）", cpu_usage);

        println!();
    }
}
