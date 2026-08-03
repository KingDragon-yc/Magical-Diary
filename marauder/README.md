# Marauder's Map（活点地图）

与魔法日记共用 `riddle-web` 入口。打开首页后选择「活点地图」。

启动后只有一张空白羊皮纸。写下誓词，内置的武汉市第六中学校园图会随墨迹和脚印苏醒；写上封印语，再变回白纸。Kimi 会先尽力誊写潦草笔迹，程序再按字符数量和相似度容错匹配；明显过短、无关或无法辨认的内容仍显示 `ERROR`。

> 非官方同人小作品，仅供学习与娱乐。

## 启动

```bash
cargo build --release --bin riddle-web
MARAUDER_MOCK=1 \
MARAUDER_MOCK_TRANSCRIPT="I solemnly swear that I am up to no good" \
./target/release/riddle-web
# 打开 http://127.0.0.1:9314 → 活点地图
```

Mock 模式也会判断 `MARAUDER_MOCK_TRANSCRIPT`，不会让任意笔迹打开地图。正式使用时去掉 Mock，在首次设置页填写：

1. **Kimi API Key**（识别手写口令）

配置写入：

```text
$HOME/.config/marauder/oracle.env
```

## 口令

- 羊皮纸封印时只接受：`I solemnly swear that I am up to no good` / `我庄严发誓我不干好事`
- 地图展开时只接受：`Mischief managed` / `恶作剧完成`
- 在错误的状态重复另一句咒语，也会显示 `ERROR`

## 默认校园图

地图按武汉市第六中学（湖北省武汉市江岸区球场路 64 号）的 OpenStreetMap 真实数据生成：校园边界、16 栋建筑、内部道路、操场、球场和林地共用同一套坐标。生成结果位于 `web/map/campus-data.js`，随程序一起打包；加载和显影都不请求第三方地图服务，断网时也能正常展示。旧版保存的高德 Key 会继续保留，留待以后扩展“更换学校 / 生成其他地点地图”时使用。

校园图保留了 OSM 中钟楼、行政楼、二号楼、三号楼与操场的实际位置和建筑折角。三号楼采用 24 个节点的真实外轮廓，并以虚线标出三组相接翼楼。

地图展开后可短按前四座建筑的真实轮廓，单独放大查看建筑形状；点 `×` 或详情页空白处返回校园全图。画布会按移动距离区分轻点与书写：轻点建筑会立即放大，轻点其他位置不会提交 API；形成连续笔画时才会在停笔后识别封印语。

### 更新校园数据

地图数据来自 OpenStreetMap，遵循 ODbL，页面右下角保留了 `© OpenStreetMap contributors` 署名。需要更新或替换学校时，先把目标范围导出为 OSM XML，再运行：

```bash
node scripts/import-osm-campus.mjs path/to/campus.osm.xml web/map/campus-data.js
```

转换脚本会以 OSM way `1323849877` 为当前校园边界，并用真实经纬度生成羊皮纸坐标。若更换学校，需要在脚本开头同步修改校园 boundary way 以及四座可交互建筑的 way ID。这个取数思路与 Arnis 相同：读取 OSM 建筑、道路和地块数据，再转成目标场景需要的几何。

## 当前局限

- 当前校园图是构建时生成的 OpenStreetMap 离线快照，不会在运行时自动同步道路或建筑变化。
- 页面上的足迹是地图展开时播放的预设显影动画，只用于营造活点地图效果；当前版本没有接入 GPS、Wi-Fi 探测、蓝牙信标或监控视频，也不会识别、定位或追踪附近设备与现实人物。
- 接入浏览器定位时，每台参与设备都必须主动打开 HTTPS 页面并授权精确位置。露天区域可能获得较好的结果，楼内和楼群之间容易出现十几米乃至更大的漂移，因此无法保证校园内 3–5 米精度。
- 仅连接同一个 Wi-Fi 只能用于网络通信，普通网页无法由此获得其他客户端的物理位置。区域级自动定位仍需校园 AP 管理数据、Wi-Fi RTT、BLE 基站、二维码检查点或摄像头等额外设施与明确授权。
- 钟楼、行政楼、二号楼和三号楼由指定 OSM way ID 绑定；若重新导入的数据修改了这些 ID，需要同步更新 `scripts/import-osm-campus.mjs` 中的映射。
- Kimi 在地图模式下仅负责识别开合口令，不参与人员定位、路线推断或监控分析。

如果以后加入实时足迹，建议采用参与者主动加入的区域签到或信标方案，只上传化名、区域和短期时间戳，并为数据设置自动过期时间。不要扫描或长期保存未授权设备的 MAC、影像或活动轨迹。

## 页面

- 选择页：`/`
- 地图：`/map/`
- 日记：`/diary/`
- 左上角 ⌂ 返回选择；右上角 ◇ 全屏 / 长按重配密钥

## 动画灵感

地图显影和逐步脚印的视觉思路参考了 [icochi/The-Marauders-Map](https://github.com/icochi/The-Marauders-Map)（MIT License）。本项目针对触控手写、状态机和内置校园图重新实现。

校园几何数据：© [OpenStreetMap contributors](https://www.openstreetmap.org/copyright)，ODbL。
