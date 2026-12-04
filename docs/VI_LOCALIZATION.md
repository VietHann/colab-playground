# Việt hóa Colab Playground

Bản thử nghiệm: 251/735 chuỗi gốc được dịch, phần còn lại giữ tiếng Anh. Ngôn ngữ mặc định vẫn theo hệ điều hành. Ely có vi-VN. Chưa chạy Rust CI và kiểm tra giao diện. Không thay đổi OAuth, runtime hay giới hạn CU.

Trước khi hợp nhất: dịch phần còn lại, giữ biến nội suy và cảnh báo chi phí/quyền truy cập; chạy cargo fmt --all, cargo test -p colab-playground, CI và thử chế độ mock trên Ubuntu. Giữ MIT và ghi công upstream.

Lộ trình: hồ sơ xác thực độc lập theo hỗ trợ CLI, giám sát CU và GPU/CPU/RAM/VRAM, job training/log/checkpoint/resume, SSH/VS Code, tệp từ xa, thông báo tùy chọn và đóng gói Linux. Tuân thủ giới hạn dịch vụ. Chỉ phát hành sau kiểm thử.
