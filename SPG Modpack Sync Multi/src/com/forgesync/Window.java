package com.forgesync;

import java.awt.BorderLayout;
import java.awt.Dimension;
import java.awt.Font;
import java.awt.event.WindowAdapter;
import java.awt.event.WindowEvent;
import java.util.concurrent.CountDownLatch;
import java.util.concurrent.atomic.AtomicBoolean;
import javax.swing.BorderFactory;
import javax.swing.JButton;
import javax.swing.JFrame;
import javax.swing.JLabel;
import javax.swing.JPanel;
import javax.swing.JProgressBar;
import javax.swing.JScrollPane;
import javax.swing.JTextArea;
import javax.swing.SwingUtilities;
import javax.swing.Timer;
import javax.swing.UIManager;
import javax.swing.WindowConstants;

/** Ventana de progreso. Todos los métodos se pueden llamar desde cualquier hilo. */
final class Window {
    private final CountDownLatch closed = new CountDownLatch(1);
    private final AtomicBoolean cancelled;
    private JFrame frame;
    private JLabel status;
    private JProgressBar bar;
    private JTextArea console;
    private JButton button;
    private boolean finished;

    private Window(AtomicBoolean cancelled) {
        this.cancelled = cancelled;
    }

    /** Crea y muestra la ventana. Devuelve null si no se puede (sin pantalla). */
    static Window open(Launcher launcher, AtomicBoolean cancelled) {
        Window w = new Window(cancelled);
        try {
            SwingUtilities.invokeAndWait(() -> w.build(launcher));
            return w;
        } catch (Exception | Error e) {
            System.out.println("[SPG Sync] Sin ventana: " + e);
            return null;
        }
    }

    private void build(Launcher launcher) {
        try {
            UIManager.setLookAndFeel(UIManager.getSystemLookAndFeelClassName());
        } catch (Exception ignored) {
            // Se queda el aspecto por defecto.
        }
        frame = new JFrame("SPG Modpack Sync " + Config.SYNC_VERSION + " (" + launcher.displayName + ")");
        frame.setDefaultCloseOperation(WindowConstants.DO_NOTHING_ON_CLOSE);
        frame.addWindowListener(new WindowAdapter() {
            @Override
            public void windowClosing(WindowEvent e) {
                onButton();
            }
        });

        status = new JLabel("Iniciando...");
        status.setFont(status.getFont().deriveFont(Font.BOLD));
        bar = new JProgressBar();
        bar.setIndeterminate(true);
        bar.setStringPainted(false);
        console = new JTextArea();
        console.setEditable(false);
        console.setFont(new Font(Font.MONOSPACED, Font.PLAIN, 11));
        JScrollPane scroll = new JScrollPane(console);
        scroll.setPreferredSize(new Dimension(560, 220));
        button = new JButton("Cancelar");
        button.addActionListener(e -> onButton());

        JPanel top = new JPanel(new BorderLayout(0, 6));
        top.add(status, BorderLayout.NORTH);
        top.add(bar, BorderLayout.SOUTH);
        JPanel bottom = new JPanel(new BorderLayout());
        bottom.add(button, BorderLayout.EAST);
        JPanel root = new JPanel(new BorderLayout(0, 8));
        root.setBorder(BorderFactory.createEmptyBorder(10, 10, 10, 10));
        root.add(top, BorderLayout.NORTH);
        root.add(scroll, BorderLayout.CENTER);
        root.add(bottom, BorderLayout.SOUTH);

        frame.setContentPane(root);
        frame.pack();
        frame.setLocationRelativeTo(null);
        frame.setVisible(true);
    }

    /** Antes de terminar: cancela. Después: cierra. */
    private void onButton() {
        if (!finished) {
            cancelled.set(true);
            status.setText("Cancelando...");
            button.setEnabled(false);
        }
        close();
    }

    void setStatus(String msg) {
        SwingUtilities.invokeLater(() -> status.setText(msg));
    }

    void append(String msg) {
        SwingUtilities.invokeLater(() -> {
            console.append(msg + "\n");
            console.setCaretPosition(console.getDocument().getLength());
        });
    }

    void setProgress(int done, int total) {
        SwingUtilities.invokeLater(() -> {
            if (total <= 0) {
                bar.setIndeterminate(true);
            } else {
                bar.setIndeterminate(false);
                bar.setMaximum(total);
                bar.setValue(done);
            }
        });
    }

    /**
     * Marca el final. Con éxito se cierra sola tras {@code autoCloseMs} (si es mayor que 0);
     * con error se queda abierta para que se pueda leer.
     */
    void finish(String msg, boolean ok, int autoCloseMs, String buttonText) {
        SwingUtilities.invokeLater(() -> {
            finished = true;
            status.setText(msg);
            bar.setIndeterminate(false);
            bar.setMaximum(1);
            bar.setValue(ok ? 1 : 0);
            button.setText(buttonText);
            button.setEnabled(true);
            button.requestFocusInWindow();
            if (ok && autoCloseMs > 0) {
                Timer t = new Timer(autoCloseMs, e -> close());
                t.setRepeats(false);
                t.start();
            }
        });
    }

    void close() {
        SwingUtilities.invokeLater(() -> {
            if (frame != null) frame.dispose();
            closed.countDown();
        });
    }

    void waitClosed() throws InterruptedException {
        closed.await();
    }
}
