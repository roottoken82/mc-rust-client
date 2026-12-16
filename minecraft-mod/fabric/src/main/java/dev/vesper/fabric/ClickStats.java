package dev.vesper.fabric;

import java.util.ArrayDeque;
import java.util.Deque;
import net.minecraft.client.MinecraftClient;
import org.lwjgl.glfw.GLFW;

/** Sliding one-second click counters for the CPS HUD element. */
public final class ClickStats {
    private static final long WINDOW_MS = 1000L;
    private static final Deque<Long> LEFT = new ArrayDeque<>();
    private static final Deque<Long> RIGHT = new ArrayDeque<>();

    private ClickStats() {}

    public static void onMouseButton(int button) {
        MinecraftClient client = MinecraftClient.getInstance();
        if (client != null && client.currentScreen != null) {
            return;
        }
        long now = System.currentTimeMillis();
        if (button == GLFW.GLFW_MOUSE_BUTTON_LEFT) {
            record(LEFT, now);
        } else if (button == GLFW.GLFW_MOUSE_BUTTON_RIGHT) {
            record(RIGHT, now);
        }
    }

    private static void record(Deque<Long> deque, long now) {
        synchronized (deque) {
            prune(deque, now);
            deque.addLast(now);
        }
    }

    private static int count(Deque<Long> deque, long now) {
        synchronized (deque) {
            prune(deque, now);
            return deque.size();
        }
    }

    private static void prune(Deque<Long> deque, long now) {
        while (!deque.isEmpty() && now - deque.peekFirst() > WINDOW_MS) {
            deque.removeFirst();
        }
    }

    public static int leftCps() {
        return count(LEFT, System.currentTimeMillis());
    }

    public static int rightCps() {
        return count(RIGHT, System.currentTimeMillis());
    }
}
