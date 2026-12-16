package dev.rosty.forge;

import net.minecraftforge.api.distmarker.Dist;
import net.minecraftforge.fml.common.Mod;
import net.minecraftforge.fml.javafmlmod.FMLJavaModLoadingContext;
import net.minecraftforge.fml.loading.FMLEnvironment;

/**
 * Forge 1.21.1 entrypoint. Client-only wiring lives in {@link RostyForgeClient}
 * so the class is only loaded on the physical client.
 */
@Mod(RostyForge.MOD_ID)
public final class RostyForge {
    public static final String MOD_ID = "rosty";

    public RostyForge(FMLJavaModLoadingContext context) {
        if (FMLEnvironment.dist == Dist.CLIENT) {
            RostyForgeClient.init(context.getModEventBus());
        }
    }
}
