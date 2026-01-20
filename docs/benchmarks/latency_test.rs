// 延迟诊断：测量每个环节的实际耗时
use nokhwa::CallbackCamera;
use nokhwa::Camera;
use nokhwa::pixel_format::RgbAFormat;
use nokhwa::utils::{CameraIndex, RequestedFormat, RequestedFormatType, Resolution};
use std::sync::{
    atomic::{AtomicU64, Ordering},
    Arc,
};
use std::time::Instant;

fn main() {
    println!("=== 延迟诊断工具 ===\n");

    for cam_idx in [0, 1] {
        println!("摄像头 {cam_idx}:");
        println!("{}", "=".repeat(60));

        let requested = RequestedFormat::new::<RgbAFormat>(RequestedFormatType::AbsoluteHighestResolution);
        let mut raw_cam = match Camera::new(CameraIndex::Index(cam_idx), requested) {
            Ok(c) => c,
            Err(e) => {
                println!("  ✗ 无法打开: {e}\n");
                continue;
            }
        };

        // 获取实际格式
        let res = raw_cam.resolution();
        let fmt = raw_cam.camera_format();
        println!("  分辨率: {}x{}", res.width(), res.height());
        println!("  格式: {:?}", fmt);
        println!("  帧率: {}fps", fmt.frame_rate());

        // 转换为 CallbackCamera
        let counter = Arc::new(AtomicU64::new(0));
        let counter_cb = counter.clone();
        let mut cam = CallbackCamera::with_custom(raw_cam, move |_buf| {
            counter_cb.fetch_add(1, Ordering::Relaxed);
        });

        if let Err(e) = cam.open_stream() {
            println!("  ✗ 无法打开流: {e}\n");
            continue;
        }

        println!("\n  测量 100 帧的解码性能...");
        std::thread::sleep(std::time::Duration::from_millis(500)); // 等待稳定

        let mut decode_times = Vec::new();
        let mut frame_intervals = Vec::new();
        let mut last_time = Instant::now();

        for i in 0..100 {
            // 等待新帧
            let start_count = counter.load(Ordering::Relaxed);
            while counter.load(Ordering::Relaxed) == start_count {
                std::thread::sleep(std::time::Duration::from_micros(100));
            }

            let now = Instant::now();
            frame_intervals.push(now.duration_since(last_time).as_micros() as f64 / 1000.0);
            last_time = now;

            // 测量解码时间
            let decode_start = Instant::now();
            if let Ok(frame) = cam.last_frame() {
                let mut buffer = vec![0u8; (res.width() * res.height() * 4) as usize];
                let _ = frame.decode_image_to_buffer::<RgbAFormat>(&mut buffer);
            }
            let decode_time = decode_start.elapsed().as_micros() as f64 / 1000.0;
            decode_times.push(decode_time);

            if (i + 1) % 20 == 0 {
                print!(".");
                std::io::Write::flush(&mut std::io::stdout()).unwrap();
            }
        }

        println!("\n");

        // 统计
        decode_times.sort_by(|a, b| a.partial_cmp(b).unwrap());
        frame_intervals.sort_by(|a, b| a.partial_cmp(b).unwrap());

        let avg_decode = decode_times.iter().sum::<f64>() / decode_times.len() as f64;
        let p50_decode = decode_times[decode_times.len() / 2];
        let p95_decode = decode_times[decode_times.len() * 95 / 100];
        let max_decode = decode_times.last().unwrap();

        let avg_interval = frame_intervals.iter().sum::<f64>() / frame_intervals.len() as f64;
        let actual_fps = 1000.0 / avg_interval;

        println!("  解码耗时 (ms):");
        println!("    平均: {:.2}", avg_decode);
        println!("    P50:  {:.2}", p50_decode);
        println!("    P95:  {:.2}", p95_decode);
        println!("    最大: {:.2}", max_decode);
        println!("\n  帧间隔:");
        println!("    平均: {:.2}ms ({:.1}fps)", avg_interval, actual_fps);
        println!("    目标: {:.2}ms ({}fps)", 1000.0 / fmt.frame_rate() as f64, fmt.frame_rate());

        // 判断瓶颈
        let target_frame_time = 1000.0 / fmt.frame_rate() as f64;
        if avg_decode > target_frame_time * 0.8 {
            println!("\n  ⚠️  解码是瓶颈！解码耗时接近或超过帧间隔");
            println!("      建议：降低分辨率或切换到更快的格式（YUYV/NV12）");
        } else if actual_fps < fmt.frame_rate() as f64 * 0.9 {
            println!("\n  ⚠️  实际帧率低于设备帧率，可能是队列/调度问题");
        } else {
            println!("\n  ✓ 性能正常");
        }

        println!();
    }
}
