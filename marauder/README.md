# Marauder's Map（活点地图）

受 [Magical Diary](../README.md) 手写交互启发的《哈利·波特》活点地图原型。

在空白羊皮纸上写下口令，地图苏醒；写上封印语，再变回白纸。地图选区与轨迹将在下一步接入高德。

> 非官方同人小作品，仅供学习与娱乐。

## 当前已实现

- 羊皮纸手写画布（压感、停笔自动提交、墨迹吸入）
- 启动口令（英 / 中任一）  
  - `I solemnly swear that I am up to no good`  
  - `我庄严发誓我不干好事`
- 封印口令  
  - `Mischief managed`  
  - `恶作剧完成`
- 开合过渡动画与脚印轨迹占位
- 地图层占位（下一步接高德选区）
- 视觉模型识别手写（复用 Kimi / OpenAI 兼容接口）
- `MARAUDER_MOCK=1` 本地演示（任意笔画即可开合，不调 API）

## 启动

```bash
cargo build --release --bin marauder-web
MARAUDER_MOCK=1 ./target/release/marauder-web
```

浏览器打开：

```text
http://127.0.0.1:9315
```

正式识别手写时，去掉 `MARAUDER_MOCK`，配置与魔法日记相同的 Kimi Key（`oracle.env` 或首次启动页填写）。也可复用已有：

```text
$HOME/.config/riddle/oracle.env
```

端口默认 `9315`（日记是 `9314`），可用 `MARAUDER_WEB_BIND` 覆盖。

## 下一步：高德选区 — 你需要额外准备什么？

当前 Cursor 环境里**没有**高德 MCP 工具。地图阶段建议直接用 **高德 Web 端 JS API 2.0**（浏览器里选区最合适），你这边提前准备：

1. **高德开放平台账号**  
   打开 [lbs.amap.com](https://lbs.amap.com/) 注册 / 登录开发者。

2. **Web 端（JS API）Key**  
   控制台 → 应用管理 → 创建应用 → 添加 Key，**服务平台选「Web端(JS API)」**。

3. **安全密钥 `securityJsCode`**  
   2021-12-02 之后申请的 Key 必须配对安全密钥。本地演示可用明文：

   ```js
   window._AMapSecurityConfig = { securityJsCode: '你的安全密钥' };
   ```

   正式环境更建议走服务端代理，避免密钥进前端。

4. **选区能力**  
   行政区边界用插件 `AMap.DistrictSearch`（`extensions: 'all'` 拿 `boundaries`，再画 `AMap.Polygon`）。  
   若要手绘多边形选区，再开 `AMap.MouseTool` / `AMap.PolygonEditor`。

5. **可选：Web 服务 Key**  
   若以后在 Rust 服务端拉行政区或 POI，再单独申请「Web服务」Key（与 JS API Key 不同）。

6. **域名 / Referer 白名单**  
   平板本机 `127.0.0.1` 一般可直接测；若部署到公网域名，在控制台给 Key 配好白名单。

准备好后把 **JS API Key** 和 **securityJsCode** 发给我（或写进本地 `marauder.env`，勿提交仓库），就可以做地图层选区。

示例本地文件（不要提交）：

```env
# marauder.env
AMAP_JS_KEY=你的_Web_JS_Key
AMAP_SECURITY_CODE=你的_安全密钥
```

## 交互说明

1. 空白纸上用手写笔写下启动口令，停笔约 2.8 秒。  
2. 墨迹吸入后，若识别成功，羊皮纸展开为地图占位界面。  
3. 在地图界面写下封印口令，地图合上，回到空白纸。  
4. 右上角淡菱形：单击全屏；长按约 1.2 秒重填 API Key。
