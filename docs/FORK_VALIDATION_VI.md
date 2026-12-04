# Kiểm tra fork trước khi phát hành

Nhánh `feat/vi-localization` là bản phát triển. Không tạo release hoặc merge trước khi các kiểm tra bên dưới đạt.

- Metadata Cargo trỏ về VietHann/colab-playground để app không tự tìm bản cập nhật của upstream và thay mất bản Việt hóa. Giữ nguyên ghi công upstream, giấy phép MIT và xác minh chữ ký. Fork chưa có khóa ký phát hành riêng; không vô hiệu hóa xác minh chữ ký để phát hành.
- Chạy bộ kiểm tra local (không cần đăng nhập Colab, không gọi Telegram thật):

```bash
python3 -m unittest discover -s scripts -p 'test_*.py' -v
cargo fmt --all -- --check
cargo clippy --workspace --all-targets --locked -- -D warnings
cargo clippy -p colab-playground --no-default-features --locked -- -D warnings
cargo test --workspace --locked
```

Rust theo phiên bản workspace (xem Cargo.toml). Ubuntu cần phụ thuộc GPUI như CI upstream. Không thay Cargo.lock bằng phiên bản chưa kiểm tra.
- Nếu GitHub Actions của fork chưa bật: mở trang Actions của fork, kiểm tra thông báo cho phép chạy workflow. Không chạy Release/Package; chỉ dùng CI.
- Thử giao diện mock trước khi dùng tài khoản thật. Kiểm tra tiếng Việt, cuộn bảng, biểu đồ, các nút mở công cụ, thay đổi cài đặt và thoát ứng dụng.
- Đối với runtime thật: chỉ dùng một runtime đã được người dùng cho phép, không khởi tạo VM thử nghiệm ngoài ý muốn. Không tự sửa OAuth hay giới hạn CU.
- Terminal nhúng, trình quản lý tệp native, keyring Telegram, lưu lịch sử liên tục vẫn chưa hoàn thành.
