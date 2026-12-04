# Lưu trữ lịch sử monitor trên máy

Sau khi bấm Xuất báo cáo (JSON) trong app, có thể nhập các tệp vào SQLite bằng Python 3, không cần cài dependency. Dữ liệu chỉ lưu local, không gọi Colab hay Telegram.

```bash
python3 scripts/monitor_archive.py --db ~/.local/share/colab-playground/monitor.sqlite import --group longhorn-account-a /path/to/monitor-*.json
python3 scripts/monitor_archive.py --db ~/.local/share/colab-playground/monitor.sqlite list
python3 scripts/monitor_archive.py --db ~/.local/share/colab-playground/monitor.sqlite csv --group longhorn-account-a epochs > epochs.csv
```

Có thể thay epochs bằng balances hoặc resources. Dùng --mock khi xuất dữ liệu mô phỏng. Chọn group khác nhau cho từng tài khoản và đợt chạy để tránh trộn lịch sử, vì báo cáo JSON không chứa mã tài khoản/runtime. File nhập trùng byte trong cùng group chỉ lưu một lần. CSV epoch/balance loại bỏ dòng giống nhau; nếu có báo cáo sửa đổi cho cùng epoch, giữ các giá trị khác nhau để kiểm tra. Resource chỉ có thứ tự trong mỗi báo cáo, không suy diễn timestamp từng mẫu. Số dư CU không phải chi phí tiêu thụ. Archive lưu tên job, số liệu và timestamp; không lưu đường dẫn checkpoint, nội dung file, email, token hay dữ liệu JSON thô. Không nhập báo cáo không tin cậy hoặc đặt bí mật trong tên job/group.

Đây là công cụ CLI offline, chưa tích hợp tự ghi vào GPUI, chưa thay thế lịch sử RAM hiện có. Không tự xóa dữ liệu; người dùng quản lý file SQLite và báo cáo gốc. Kiểm thử: python3 -m unittest discover -s scripts -p 'test_monitor_archive.py' -v.

## Tự lưu snapshot từ giao diện
Cài đặt → Lưu trữ giám sát → Tự lưu báo cáo xuống máy. Mặc định tắt. Sau khi lấy mẫu tài nguyên thành công, app lưu snapshot đầu tiên, sau đó tối đa một snapshot mỗi 10 phút trên runtime đó. Không tạo runtime, không tăng tần suất polling và không tự bật giám sát. Nếu tác vụ xuất đang bận, bỏ qua lần đó. Các snapshot nằm trong monitor-exports/auto/<nhóm-ngẫu-nhiên>/ dưới thư mục cấu hình; mỗi runtime được một nhóm riêng trong phiên app hiện tại. Khi khởi động lại app có thể sinh nhóm mới. File không tự xóa, hãy quản lý dung lượng. Dùng cùng tên group khi nhập các file cùng đợt vào SQLite; nhập SQLite vẫn là bước offline thủ công. Không lưu endpoint, email, token hoặc checkpoint path theo cấu trúc export. Tắt tùy chọn ngăn các lần lưu mới, không xóa dữ liệu đã lưu hoặc ngắt một lần ghi đang chạy.

## Đồng bộ SQLite từ Cài đặt
Nút Đồng bộ SQLite nhập các snapshot tự lưu trong thư mục monitor-exports/auto vào monitor.sqlite bên trong thư mục cấu hình. Chỉ Linux/macOS có Python 3 và SQLite local. Chạy helper được nhúng trong bản dựng, không tải script từ mạng, không gọi Colab, có timeout 60 giây. Giữ nguyên file gốc; nhóm auto-<id> tách riêng từng đợt runtime. Chạy lại bỏ qua báo cáo trùng và hiển thị số mới/trùng/lỗi. Có thể dùng CLI `sync-auto --root /path/to/monitor-exports/auto`. Chưa tự nhập ngay sau mỗi lần lấy mẫu; nút đồng bộ là thao tác chủ động, không phải trình xem lịch sử SQLite trong app.

Tùy chọn Tự nhập vào SQLite (mặc định tắt, cần bật tự lưu báo cáo) nhập từng snapshot mới ngay sau khi ghi JSON, không quét lại toàn bộ lịch sử mỗi lần. Nếu SQLite lỗi hoặc không có Python, JSON vẫn còn; dùng Đồng bộ SQLite để nhập lại. Cả hai dùng cùng nhóm auto-<id> và chống trùng theo nội dung. Không tăng polling, không tải dữ liệu từ Colab. Trình xem lịch sử trong app chưa được bổ sung.
