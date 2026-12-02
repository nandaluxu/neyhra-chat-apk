package id.neyhra.chat;

import android.app.NativeActivity;

/** Host untuk libneyhra.so (Rust + Slint). */
public class MainActivity extends NativeActivity {
    @Override
    protected void onDestroy() {
        super.onDestroy();
        // Kode Rust memakai state global; supaya pembukaan berikutnya selalu bersih,
        // proses dihentikan saat aplikasi benar-benar ditutup.
        if (isFinishing()) {
            System.exit(0);
        }
    }
}
