# Công cụ runtime (bản thử nghiệm)

## Terminal và tệp tin
Mở Plugins → Terminal và tệp tin, chọn runtime đang chạy của tài khoản hiện tại. Chỉ hỗ trợ runtime được app quản lý. Công cụ không được phép cấp VM mới; backend và UI đều kiểm tra. Chọn command để chạy một lệnh Bash trong /content (120 giây), list để liệt kê tối đa 200 mục hoặc preview để đọc tối đa 64 KiB văn bản. Kết quả ở nhật ký plugin. Không phải PTY, không hỗ trợ nhập tương tác, không có quản lý upload/download/delete bằng giao diện. Lệnh có quyền của runtime; không nhập bí mật, chỉ chạy mã tin cậy và không đọc dữ liệu nhạy cảm. Không cung cấp dịch vụ web công khai.

## SSH / VS Code / SFTP
Chỉ áp dụng nếu runtime đã có dịch vụ SSH hợp lệ nghe ở cổng 22 và người dùng có quyền truy cập. Dùng chức năng chuyển tiếp cổng có sẵn, chọn remote 22 và local một cổng còn trống (ví dụ 2222). Khi tunnel Up, app cung cấp các nút sao chép lệnh SSH, SFTP, đoạn cấu hình SSH và lệnh VS Code Remote SSH. Cấu hình phải được người dùng tự kiểm tra và thêm vào ~/.ssh/config; cần cài Remote - SSH. Xác minh host key và giữ kiểm tra khóa máy chủ của OpenSSH. App không tạo sshd, không tự mở kết nối mới, không sửa cấu hình SSH, không tự phân phối khóa, không tắt xác minh host key. Colab chỉ hỗ trợ một kết nối SSH transport; đóng tunnel khi không cần. Đóng tunnel không dừng tính phí runtime. Chưa xác nhận port 22 khả dụng trên mọi runtime.

## Telegram
Chạy helper trên máy local, không chạy trên Colab. Cho phép điều khiển CLI ở chế độ đọc để đọc trạng thái tác vụ, không cần cấp quyền thay đổi chỉ để nhận thông báo.

```bash
python3 scripts/telegram_notify.py --test
python3 scripts/telegram_notify.py --operation ID_TAC_VU
```

Nhập bot token và chat ID khi được hỏi; token không hiện khi nhập. Hoặc dùng biến môi trường CPG_TELEGRAM_BOT_TOKEN và CPG_TELEGRAM_CHAT_ID đã được cung cấp an toàn. Chỉ gửi ID tác vụ và trạng thái cuối; không gửi log, thông tin tài khoản hoặc nội dung checkpoint. Theo dõi một operation của ctl, không phải mọi sự kiện của app. Helper phải còn chạy và app còn giữ operation; không tự khởi động cùng hệ thống, chưa tích hợp vào giao diện. Không gửi thông báo khi chỉ hết thời gian theo dõi và không tác động tới job.

## Kiểm thử
Chạy `python3 -m unittest discover -s scripts -p 'test_*.py'` và kiểm thử Rust/GPUI trước khi phát hành. Chưa xác nhận build, kết nối Colab thật hoặc gửi Telegram thật.

## Nâng cấp desktop Linux
Tunnel cổng 22 ở trạng thái Up có nút mở GNOME Terminal (SSH tương tác trong cửa sổ ngoài), trình quản lý tệp qua GIO/SFTP và VS Code. Cần các chương trình tương ứng đã được cài và SSH/SFTP hợp lệ; VS Code cần cấu hình alias thủ công. Không phải PTY nhúng trong GPUI hay file manager tự viết. Không có tự động sửa SSH config. Cài đặt → Telegram có nút gửi thử từ máy local, đọc hai biến môi trường nêu trên, không lưu token. Thông báo tác vụ vẫn dùng helper local. Cài đặt → Chung có preset tiếng Việt + dark mode; giữ nguyên cấu hình hiện tại cho đến khi người dùng chọn.

Nút Terminal và tệp tin trên runtime mở biểu mẫu plugin, chọn trước runtime nếu vẫn tồn tại và thuộc tài khoản đang dùng. Liệt kê tệp có kích thước byte và thời điểm sửa. Telegram có công tắc thông báo kết quả plugin, mặc định tắt; chỉ gửi câu cố định khi plugin mới báo sẵn sàng, lỗi hoặc hủy, không gửi lại khi reattach và không gửi log/tên job/email. Token/chat ID vẫn cung cấp qua môi trường local, chưa có trường lưu keyring. Không phải thông báo mọi job training.
