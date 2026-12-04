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

## Nhiều job và resume thủ công
Sử dụng `from training_status import report_job` thay cho `report` khi chạy nhiều job, đặt tên khác nhau (ví dụ baseline và ldf). App đọc tối đa 16 báo cáo gần đây, mỗi báo cáo là trạng thái cuối script tự ghi; báo cáo cũ không xác minh tiến trình còn sống. Không xóa báo cáo hoặc checkpoint tự động. Bản cũ dùng report vẫn hoạt động. Để xác minh checkpoint tồn tại và không rỗng, chạy `python3 scripts/resume_training.py --checkpoint /path/last.pt --check-only` trên máy chứa checkpoint. Resume bằng `python3 scripts/resume_training.py --checkpoint /path/last.pt -- python train.py --resume '{checkpoint}'` nếu script train thực sự hỗ trợ cờ --resume. Helper không giải mã checkpoint, không bảo đảm tương thích và không tạo runtime. Chỉ sử dụng checkpoint tin cậy.

## Lịch sử epoch và ETA
Giữ tối đa 60 báo cáo epoch khác nhau mỗi job trong RAM của app, xóa khi runtime kết thúc hoặc job không còn trong báo cáo. Hai biểu đồ loss và validation loss dùng thang đo riêng và hỗ trợ giá trị âm. Ước tính thời gian mỗi epoch từ tối đa 6 báo cáo gần nhất; ETA chỉ hiện cho trạng thái running và đủ dữ liệu, bao gồm thời gian tạm dừng/độ trễ báo cáo. Không lưu lịch sử sau khi app đóng, không suy diễn quá trình train còn sống.

## Xuất báo cáo xuống máy
Sau khi lấy mẫu, bấm Xuất báo cáo (JSON) trên runtime. Tệp được ghi vào thư mục monitor-exports bên trong thư mục cấu hình ứng dụng, mỗi lần xuất có tên riêng. Bao gồm mẫu tài nguyên cuối, lịch sử CPU/GPU theo thứ tự lấy mẫu, lịch sử epoch và số dư CU của tài khoản. Không chứa mã tài khoản, email, endpoint, token hay đường dẫn checkpoint theo cấu trúc báo cáo; tên job do người dùng đặt vẫn được giữ, không đưa bí mật vào tên job. Đây là ảnh chụp lịch sử có giới hạn, không phải cơ sở dữ liệu tự động lưu liên tục. Không cần gọi Colab hoặc thay đổi runtime để xuất.

## Cập nhật độ chính xác của lịch sử
Báo cáo validation/checkpoint đến sau trong cùng epoch cập nhật dữ liệu điểm đó, nhưng giữ thời điểm quan sát đầu tiên để không làm sai lệch thời gian mỗi epoch. Bỏ qua báo cáo có timestamp cũ. Nếu một lần lấy mẫu không có job nào, giữ lịch sử hiện có thay vì xóa toàn bộ. Lịch sử vẫn chỉ ở RAM trừ khi người dùng xuất JSON.
