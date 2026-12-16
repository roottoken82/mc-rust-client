package dev.vesper.forge;

import dev.vesper.mojmap.MojmapClient;
import net.minecraft.resources.ResourceLocation;
import net.minecraftforge.client.event.AddGuiOverlayLayersEvent;
import net.minecraftforge.client.event.InputEvent;
import net.minecraftforge.client.event.RegisterKeyMappingsEvent;
import net.minecraftforge.common.MinecraftForge;
import net.minecraftforge.event.TickEvent;
import net.minecraftforge.eventbus.api.IEventBus;
import net.minecraftforge.fml.loading.FMLPaths;

/**
 * Forge 1.21.1 client wiring: key mappings (mod bus), HUD layer registration
 * ({@link AddGuiOverlayLayersEvent}, the 1.21 layered-draw replacement for
 * RenderGuiOverlayEvent), client tick and raw mouse-button input for CPS.
 */
public final class VesperForgeClient {
    private static final ResourceLocation HUD_LAYER =
            ResourceLocation.fromNamespaceAndPath(VesperForge.MOD_ID, "hud");
    private static MojmapClient client;

    private VesperForgeClient() {}

    public static void init(IEventBus modEventBus) {
        client = new MojmapClient(FMLPaths.GAMEDIR.get());
        modEventBus.addListener((RegisterKeyMappingsEvent event) -> client.registerKeys(event::register));
        modEventBus.addListener((AddGuiOverlayLayersEvent event) ->
                event.getLayeredDraw().add(
                        HUD_LAYER,
                        (graphics, deltaTracker) -> client.renderHud(graphics)
                )
        );
        MinecraftForge.EVENT_BUS.addListener((TickEvent.ClientTickEvent.Post event) -> client.onClientTick());
        MinecraftForge.EVENT_BUS.addListener((InputEvent.MouseButton.Pre event) ->
                client.onMouseButton(event.getButton(), event.getAction())
        );
    }
}
