package ax.ibr.nativeui;

import android.os.Bundle;
import android.os.CancellationSignal;
import android.os.ParcelFileDescriptor;
import android.print.PageRange;
import android.print.PrintAttributes;
import android.print.PrintDocumentAdapter;
import android.print.PrintDocumentInfo;
import java.io.File;
import java.io.FileInputStream;
import java.io.FileOutputStream;
import java.io.IOException;
import java.io.InputStream;
import java.io.OutputStream;

/** Confie un PDF déjà composé au service d'impression d'Android. */
final class PdfPrint extends PrintDocumentAdapter {
    private final Host host;
    private final long token;
    private final String title;
    private final File pdf;
    /** Toutes les pages ont été remises au système au moins une fois. */
    private boolean written;
    private String error;

    PdfPrint(Host host, long token, String title, File pdf) {
        this.host = host;
        this.token = token;
        this.title = title;
        this.pdf = pdf;
    }

    @Override
    public void onLayout(PrintAttributes old, PrintAttributes now, CancellationSignal cancel, LayoutResultCallback done, Bundle extras) {
        if (cancel.isCanceled()) {
            done.onLayoutCancelled();
            return;
        }
        // Le document est déjà mis en page : le système l'adapte au papier.
        done.onLayoutFinished(new PrintDocumentInfo.Builder(title + ".pdf").setContentType(PrintDocumentInfo.CONTENT_TYPE_DOCUMENT).build(), false);
    }

    @Override
    public void onWrite(PageRange[] pages, ParcelFileDescriptor to, CancellationSignal cancel, WriteResultCallback done) {
        // Le PDF peut être gros, et le tube lent.
        new Thread(() -> {
            String failure = null;
            try (InputStream in = new FileInputStream(pdf); OutputStream out = new FileOutputStream(to.getFileDescriptor())) {
                byte[] buffer = new byte[1 << 16];
                for (int n = in.read(buffer); n > 0 && !cancel.isCanceled(); n = in.read(buffer)) {
                    out.write(buffer, 0, n);
                }
            } catch (IOException e) {
                failure = String.valueOf(e.getMessage());
            }
            String f = failure;
            host.later(() -> {
                if (cancel.isCanceled()) {
                    done.onWriteCancelled();
                } else if (f != null) {
                    error = "impression : " + f;
                    done.onWriteFailed(f);
                } else {
                    written = true;
                    done.onWriteFinished(new PageRange[] {PageRange.ALL_PAGES});
                }
            });
        }).start();
    }

    /** L'écran d'impression est fermé : Android ne dit pas s'il a imprimé ou renoncé. */
    @Override
    public void onFinish() {
        host.reply(token, error != null ? error : (Object) written);
    }
}
