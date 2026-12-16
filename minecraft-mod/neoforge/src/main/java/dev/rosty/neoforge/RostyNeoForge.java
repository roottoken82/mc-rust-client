package dev.rosty.neoforge;

import dev.rosty.mojmap.MojmapClient;
import net.neoforged.api.distmarker.Dist;
import net.neoforged.bus.api.IEventBus;
import net.neoforged.fml.ModContainer;
import net.neoforged.fml.common.Mod;
import net.neoforged.fml.event.lifecycle.FMLClientSetupEvent;
import net.neoforged.fml.loading.FMLPaths;
import net.neoforged.neoforge.client.event.ClientTickEvent;
import net.neoforged.neoforge.client.event.InputEvent;
import net.neoforged.neoforge.client.event.RegisterKeyMappingsEvent;
import net.neoforged.neoforge.client.event.RenderGuiEvent;
import net.neoforged.neoforge.common.NeoForge;

/**
 * NeoForge 1.21.1 client adapter: wires NeoForge mod/main-bus events to the
 * shared Mojang-mapped {@link MojmapClient} (config, key mappings, HUD,
 * fullbright/zoom/graphics, mod menu and HUD editor).
 */
@Mod(value = RostyNeoForge.MOD_ID, dist = Dist.CLIENT)
public final class RostyNeoForge {
    public static final String MOD_ID = "rosty";

    private final MojmapClient client;

    public RostyNeoForge(IEventBus modEventBus, ModContainer modContainer) {
        this.client = new MojmapClient(FMLPaths.GAMEDIR.get());
        modEventBus.addListener(this::onRegisterKeyMappings);
        modEventBus.addListener(this::onClientSetup);
        NeoForge.EVENT_BUS.addListener(this::onClientTick);
        NeoForge.EVENT_BUS.addListener(this::onRenderGui);
        NeoForge.EVENT_BUS.addListener(this::onMouseButton);
    }

    private void onRegisterKeyMappings(RegisterKeyMappingsEvent event) {
        client.registerKeys(event::register);
    }

    private void onClientSetup(FMLClientSetupEvent event) {
        event.enqueueWork(client::applyGraphicsIfChanged);
    }

    private void onClientTick(ClientTickEvent.Post event) {
        client.onClientTick();
    }

    private void onRenderGui(RenderGuiEvent.Post event) {
        client.renderHud(event.getGuiGraphics());
    }

    private void onMouseButton(InputEvent.MouseButton.Pre event) {
        client.onMouseButton(event.getButton(), event.getAction());
    }
}
