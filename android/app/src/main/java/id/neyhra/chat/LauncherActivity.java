package id.neyhra.chat;

import android.app.Activity;
import android.app.ActivityManager;
import android.app.ApplicationExitInfo;
import android.content.ClipData;
import android.content.ClipboardManager;
import android.content.Context;
import android.content.Intent;
import android.content.SharedPreferences;
import android.graphics.Color;
import android.graphics.Typeface;
import android.os.Build;
import android.os.Bundle;
import android.view.Gravity;
import android.view.View;
import android.widget.Button;
import android.widget.LinearLayout;
import android.widget.ScrollView;
import android.widget.TextView;
import android.widget.Toast;

import java.io.ByteArrayOutputStream;
import java.io.File;
import java.io.FileInputStream;
import java.io.InputStream;
import java.io.PrintWriter;
import java.io.StringWriter;
import java.text.SimpleDateFormat;
import java.util.Arrays;
import java.util.Date;
import java.util.List;
import java.util.Locale;

/**
 * Pintu masuk. Memastikan libneyhra.so bisa dimuat, dan kalau sesi sebelumnya crash
 * menampilkan penyebabnya di layar (tanpa perlu adb/logcat). Kalau aman, langsung
 * membuka aplikasi Rust.
 */
public class LauncherActivity extends Activity {
    private static final String[] CRASH_FILES = {"crash-java.txt", "crash.txt"};
    private boolean libFailed = false;
    private String report = "";

    @Override
    protected void onCreate(Bundle savedInstanceState) {
        super.onCreate(savedInstanceState);

        StringBuilder sb = new StringBuilder();

        try {
            // libc++ NDK harus dimuat dulu: libc++ bawaan sistem tidak punya std::__ndk1::__hash_memory
            try {
                System.loadLibrary("c++_shared");
            } catch (Throwable ignore) {
            }
            System.loadLibrary("neyhra");
        } catch (Throwable t) {
            libFailed = true;
            sb.append("GAGAL memuat libneyhra.so:\n").append(stack(t)).append("\n\n");
        }

        for (String name : CRASH_FILES) {
            File f = new File(getFilesDir(), name);
            if (f.exists()) {
                sb.append("== ").append(name).append(" ==\n").append(read(f)).append("\n\n");
            }
        }

        String exit = lastBadExit();
        if (exit != null) sb.append(exit).append("\n");

        if (sb.length() == 0) {
            launchApp();
            return;
        }

        sb.append("== Perangkat ==\n")
          .append(Build.MANUFACTURER).append(' ').append(Build.MODEL)
          .append(" | Android ").append(Build.VERSION.RELEASE)
          .append(" (SDK ").append(Build.VERSION.SDK_INT).append(")\n")
          .append("ABI: ").append(Arrays.toString(Build.SUPPORTED_ABIS)).append('\n');
        report = sb.toString();
        showReport();
    }

    private void launchApp() {
        startActivity(new Intent(this, MainActivity.class));
        finish();
    }

    private void clearCrashFiles() {
        for (String name : CRASH_FILES) {
            new File(getFilesDir(), name).delete();
        }
    }

    // ---------- tampilan laporan ----------
    private int dp(int v) {
        return Math.round(v * getResources().getDisplayMetrics().density);
    }

    private void showReport() {
        LinearLayout root = new LinearLayout(this);
        root.setOrientation(LinearLayout.VERTICAL);
        root.setBackgroundColor(Color.parseColor("#0b0b0c"));
        root.setPadding(dp(16), dp(40), dp(16), dp(16));

        TextView title = new TextView(this);
        title.setText(libFailed ? "Aplikasi gagal dimuat" : "Sesi sebelumnya berhenti tiba-tiba");
        title.setTextColor(Color.WHITE);
        title.setTextSize(20);
        title.setTypeface(Typeface.DEFAULT_BOLD);
        root.addView(title);

        TextView hint = new TextView(this);
        hint.setText("Tekan \"Salin laporan\" lalu kirim teksnya ke pengembang.");
        hint.setTextColor(Color.parseColor("#9a9aa5"));
        hint.setTextSize(13);
        hint.setPadding(0, dp(4), 0, dp(10));
        root.addView(hint);

        ScrollView sv = new ScrollView(this);
        TextView body = new TextView(this);
        body.setText(report);
        body.setTextColor(Color.parseColor("#e6e6ea"));
        body.setTextSize(11);
        body.setTypeface(Typeface.MONOSPACE);
        body.setTextIsSelectable(true);
        sv.addView(body);
        root.addView(sv, new LinearLayout.LayoutParams(
                LinearLayout.LayoutParams.MATCH_PARENT, 0, 1f));

        LinearLayout row = new LinearLayout(this);
        row.setOrientation(LinearLayout.HORIZONTAL);
        row.setGravity(Gravity.CENTER);
        row.setPadding(0, dp(12), 0, 0);

        Button copy = new Button(this);
        copy.setText("Salin laporan");
        copy.setOnClickListener((View v) -> {
            ClipboardManager cm = (ClipboardManager) getSystemService(Context.CLIPBOARD_SERVICE);
            if (cm != null) {
                cm.setPrimaryClip(ClipData.newPlainText("neyhra-laporan", report));
                Toast.makeText(this, "Laporan disalin", Toast.LENGTH_SHORT).show();
            }
        });
        row.addView(copy, new LinearLayout.LayoutParams(0, LinearLayout.LayoutParams.WRAP_CONTENT, 1f));

        if (!libFailed) {
            Button open = new Button(this);
            open.setText("Hapus & buka");
            open.setOnClickListener((View v) -> {
                clearCrashFiles();
                launchApp();
            });
            row.addView(open, new LinearLayout.LayoutParams(0, LinearLayout.LayoutParams.WRAP_CONTENT, 1f));
        }
        root.addView(row);

        setContentView(root);
    }

    // ---------- util ----------
    private static String stack(Throwable t) {
        StringWriter sw = new StringWriter();
        t.printStackTrace(new PrintWriter(sw));
        return sw.toString();
    }

    private static String read(File f) {
        try (InputStream in = new FileInputStream(f)) {
            ByteArrayOutputStream bo = new ByteArrayOutputStream();
            byte[] buf = new byte[4096];
            int n;
            while ((n = in.read(buf)) > 0 && bo.size() < 20000) bo.write(buf, 0, n);
            return bo.toString("UTF-8");
        } catch (Throwable t) {
            return "(gagal membaca " + f.getName() + ": " + t + ")";
        }
    }

    /** Alasan proses sebelumnya berhenti (Android 11+), hanya yang tidak normal, sekali saja. */
    private String lastBadExit() {
        if (Build.VERSION.SDK_INT < 30) return null;
        try {
            ActivityManager am = (ActivityManager) getSystemService(Context.ACTIVITY_SERVICE);
            if (am == null) return null;
            List<ApplicationExitInfo> list = am.getHistoricalProcessExitReasons(getPackageName(), 0, 5);
            SharedPreferences sp = getSharedPreferences("diag", MODE_PRIVATE);
            long seen = sp.getLong("seen_exit_ts", 0L);
            long maxTs = seen;
            StringBuilder sb = new StringBuilder();
            SimpleDateFormat fmt = new SimpleDateFormat("yyyy-MM-dd HH:mm:ss", Locale.US);
            for (ApplicationExitInfo i : list) {
                long ts = i.getTimestamp();
                if (ts <= seen) continue;
                if (ts > maxTs) maxTs = ts;
                int r = i.getReason();
                if (r == 2 || r == 4 || r == 5 || r == 6 || r == 7 || r == 9 || r == 12) {
                    sb.append("== Proses berhenti ==\n")
                      .append("Waktu: ").append(fmt.format(new Date(ts))).append('\n')
                      .append("Alasan: ").append(reasonName(r)).append(" (").append(r).append(")\n")
                      .append("Status: ").append(i.getStatus()).append('\n')
                      .append("Keterangan: ").append(i.getDescription()).append("\n\n");
                }
            }
            if (maxTs > seen) sp.edit().putLong("seen_exit_ts", maxTs).apply();
            return sb.length() == 0 ? null : sb.toString();
        } catch (Throwable t) {
            return null;
        }
    }

    private static String reasonName(int r) {
        switch (r) {
            case 2: return "SIGNALED (dimatikan sinyal)";
            case 4: return "CRASH (exception Java)";
            case 5: return "CRASH_NATIVE (crash kode native/Rust)";
            case 6: return "ANR (tidak merespons)";
            case 7: return "INITIALIZATION_FAILURE";
            case 9: return "EXCESSIVE_RESOURCE_USAGE";
            case 12: return "DEPENDENCY_DIED";
            default: return "LAIN";
        }
    }
}
