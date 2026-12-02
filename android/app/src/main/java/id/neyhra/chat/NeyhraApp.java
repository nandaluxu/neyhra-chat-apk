package id.neyhra.chat;

import android.app.Application;

import java.io.File;
import java.io.FileOutputStream;
import java.io.PrintWriter;
import java.io.StringWriter;

/** Menyimpan jejak crash Java ke file supaya bisa ditampilkan lagi saat aplikasi dibuka. */
public class NeyhraApp extends Application {
    @Override
    public void onCreate() {
        super.onCreate();
        final Thread.UncaughtExceptionHandler prev = Thread.getDefaultUncaughtExceptionHandler();
        Thread.setDefaultUncaughtExceptionHandler((t, e) -> {
            try {
                StringWriter sw = new StringWriter();
                e.printStackTrace(new PrintWriter(sw));
                File f = new File(getFilesDir(), "crash-java.txt");
                try (FileOutputStream o = new FileOutputStream(f)) {
                    o.write(("Thread: " + t.getName() + "\n" + sw).getBytes("UTF-8"));
                }
            } catch (Throwable ignore) {
            }
            if (prev != null) prev.uncaughtException(t, e);
        });
    }
}
