# Việt hóa Colab Playground

Đã hoàn tất bản dịch danh mục giao diện ứng dụng: 739 khóa, 698 chuỗi khác bản tiếng Anh và 41 chuỗi giữ nguyên có chủ đích (tên sản phẩm, tên riêng, đơn vị, mã kỹ thuật và định dạng). Kiểm tra tĩnh: không thiếu khóa hoặc biến nội suy. Ely hỗ trợ vi-VN. Chưa xác nhận bản dựng Rust, lint và kiểm tra giao diện thực tế; không công bố bản phát hành cho đến khi vượt qua kiểm thử.

Ngôn ngữ mặc định theo hệ điều hành; chọn Tiếng Việt trong Settings → Language hoặc dùng locale vi-VN. Không thay đổi OAuth, runtime hoặc giới hạn CU. Giữ MIT và ghi công upstream.

## Kiểm thử trước khi hợp nhất
- Chạy cargo fmt --all, cargo test -p colab-playground và CI.
- Thử chế độ mock trên Ubuntu, chuyển đổi ngôn ngữ, kiểm tra dấu tiếng Việt, độ rộng hộp thoại, thông báo lỗi và lưu cấu hình.
- Kiểm tra các chuỗi ngoài danh mục, ví dụ log backend, tài liệu plugin và mô tả từ dịch vụ bên ngoài.

## Lộ trình nâng cấp
- Hồ sơ xác thực độc lập theo khả năng hỗ trợ của CLI chính thức; tuân thủ giới hạn dịch vụ.
- Giám sát CU và GPU/CPU/RAM/VRAM, lịch sử tiêu thụ.
- Quản lý job training, log, checkpoint/resume, SSH/VS Code, tệp từ xa.
- Thông báo tùy chọn, giao diện tối gọn, đóng gói Linux. Chỉ phát hành sau kiểm thử.

## Bổ sung
- Hai manifest plugin tích hợp (llama.cpp và notebook-job) đã có bản dịch vi-VN; log do worker sinh ra vẫn có thể bằng tiếng Anh.
- Trang Tài khoản hiển thị tối đa 24 mẫu số dư CU gần nhất, thay đổi ròng và khoảng thời gian. Không tăng tần suất polling; không coi nạp tiền là mức tiêu thụ.
- Đã bổ sung test Rust cho dữ liệu lịch sử và test UI mock; chưa chạy chúng.

## Kiểm tra tài nguyên runtime
- Nút kiểm tra thủ công cho runtime có tên thuộc tài khoản đang hoạt động. Hiển thị CPU, RAM, ổ đĩa, GPU, VRAM, nhiệt độ và thời điểm lấy mẫu.
- Không polling tự động, không cài gói trên VM và không thay đổi xác thực, chính sách dừng hay hạn mức CU. Thiếu dữ liệu hiển thị chưa rõ, không giả định bằng 0.
- Có dữ liệu mô phỏng và mã kiểm thử UI/core. Chưa chạy kiểm thử Rust hoặc thử với Colab thật.
