# Giám sát training (bản thử nghiệm)

- Bấm Kiểm tra tài nguyên hoặc bật Theo dõi trên runtime có tên của tài khoản đang dùng. Theo dõi một runtime mỗi lần, khoảng 30 giây khi trang Phiên chạy mở, không có tiến trình nền riêng trên VM. Dừng theo dõi nếu rời trang, ẩn cửa sổ, lỗi hoặc runtime không còn phù hợp. Lấy mẫu có thể ảnh hưởng cách Colab đánh giá hoạt động; không dùng để duy trì phiên hoặc vượt giới hạn.
- Lịch sử CPU và GPU tối đa 60 mẫu trong bộ nhớ, không lưu sau khi tắt ứng dụng. GPU hiển thị giá trị cao nhất giữa các GPU ở mỗi lần đo.
- CLI chính thức có một OAuth slot; tệp session của từng tài khoản đã được tách sẵn. Không chỉnh cơ chế keyring hay giả lập đăng nhập độc lập.
- Để xem tiến trình, sao chép scripts/training_status.py vào môi trường training và gọi report sau mỗi epoch:

```python
from training_status import report

report("baseline", epoch=4, epochs=200, loss=0.53, val_loss=0.57,
       learning_rate=1e-4, checkpoint="/content/drive/MyDrive/model/last.pt")
```

Gọi state="completed", "failed" hoặc "paused" nếu phù hợp. Đây là trạng thái script báo cáo, không phải xác minh process. Một báo cáo mỗi runtime; không có quản lý nhiều job trong cùng runtime, không tự phân tích log hoặc tự resume. Chỉ truyền checkpoint đã lưu; app không mở, tải hay xác minh nội dung checkpoint. Luôn lưu checkpoint ở nơi bền vững như Drive nếu đã được cấp quyền, theo cơ chế của script training. Không ghi token hoặc dữ liệu bí mật vào trường job hoặc đường dẫn.

Nút sao chép đường dẫn checkpoint hỗ trợ resume thủ công bằng script training của bạn. Không tự tải checkpoint hoặc khởi động lại job. Khi đổi tài khoản hoặc thu nhỏ vào khay hệ thống, theo dõi đang bật được tắt ngay.
