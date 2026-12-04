# Lưu trữ lịch sử monitor trên máy

Sau khi bấm Xuất báo cáo (JSON) trong app, có thể nhập các tệp vào SQLite bằng Python 3, không cần cài dependency. Dữ liệu chỉ lưu local, không gọi Colab hay Telegram.

```bash
python3 scripts/monitor_archive.py --db ~/.local/share/colab-playground/monitor.sqlite import --group longhorn-account-a /path/to/monitor-*.json
python3 scripts/monitor_archive.py --db ~/.local/share/colab-playground/monitor.sqlite list
python3 scripts/monitor_archive.py --db ~/.local/share/colab-playground/monitor.sqlite csv --group longhorn-account-a epochs > epochs.csv
```

Có thể thay epochs bằng balances hoặc resources. Dùng --mock khi xuất dữ liệu mô phỏng. Chọn group khác nhau cho từng tài khoản và đợt chạy để tránh trộn lịch sử, vì báo cáo JSON không chứa mã tài khoản/runtime. File nhập trùng byte trong cùng group chỉ lưu một lần. CSV epoch/balance loại bỏ dòng giống nhau; nếu có báo cáo sửa đổi cho cùng epoch, giữ các giá trị khác nhau để kiểm tra. Resource chỉ có thứ tự trong mỗi báo cáo, không suy diễn timestamp từng mẫu. Số dư CU không phải chi phí tiêu thụ. Archive lưu tên job, số liệu và timestamp; không lưu đường dẫn checkpoint, nội dung file, email, token hay dữ liệu JSON thô. Không nhập báo cáo không tin cậy hoặc đặt bí mật trong tên job/group.

Đây là công cụ CLI offline, chưa tích hợp tự ghi vào GPUI, chưa thay thế lịch sử RAM hiện có. Không tự xóa dữ liệu; người dùng quản lý file SQLite và báo cáo gốc. Kiểm thử: python3 -m unittest discover -s scripts -p 'test_monitor_archive.py' -v.
