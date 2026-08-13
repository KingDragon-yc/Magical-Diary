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

展开后，地图会用浏览器 Geolocation 只询问**当前这台设备**的位置，把 WGS84 坐标投到与 OSM 校园图相同的羊皮纸坐标系上，并以一对墨迹脚印和一圈淡虚线表示你大概在哪里。虚线圈随定位精度放大或缩小：露天时可能比较紧，楼内常见十几米到几十米的漂移，因此这不是针尖定位，也不宣称 3–5 米室内精度。

若有其他人也打开同一张活点地图、写下开场誓词并授权定位，本机 `riddle-web` 会把他们**自愿上报**的最新坐标短暂画在同一张羊皮纸上，每人一个化名（Padfoot、Prongs 等）和一圈淡足迹。这不是扫描同 Wi-Fi 里的手机：普通网页读不到别人的 MAC、也拿不到未打开地图的设备位置。只有已经苏醒、并同意留下脚印的浏览器才会出现；约 22 秒没有心跳就会从羊皮纸上褪去，服务器不保存历史轨迹。

默认服务只监听本机 `127.0.0.1`。要让同一 Wi-Fi 下的其他平板打开这张地图，启动时需要改绑定地址，例如：

```bash
RIDDLE_WEB_BIND=0.0.0.0:9314 \
MARAUDER_MOCK=1 \
MARAUDER_MOCK_TRANSCRIPT="I solemnly swear that I am up to no good" \
./target/release/riddle-web
# 本机 http://127.0.0.1:9314/map/
# 同网段其他设备 http://<平板的局域网IP>:9314/map/
```

注意：浏览器定位仍要求安全上下文。本机 `http://127.0.0.1` 可以；其他设备若用 `http://192.168.x.x` 打开，Chrome 等通常会拒绝 GPS。那时可用下面的 `?here=` 调试参数让足迹仍能会合，或为服务配置 HTTPS。拒绝授权、定位不可用、或不在校园附近时，羊皮纸只会给一句简短的魔法提示，而不会弹出浏览器原始报错。

不在校园里调试时，可在地址后加上开发用查询参数（`here` 会作为这台设备的脚印上报；`fellows` 只在本页画出幽灵足迹，不经过服务器）：

```text
http://127.0.0.1:9314/map/?here=campus
http://127.0.0.1:9314/map/?here=30.60536,114.28638
http://127.0.0.1:9314/map/?here=30.60536,114.28638&acc=40
http://127.0.0.1:9314/map/?here=off
http://127.0.0.1:9314/map/?here=clock&fellows=admin,three
```

两台设备（或两个浏览器标签）可以分别打开 `?here=campus` 与 `?here=clock`，展开地图后应看到彼此的化名足迹。`here=campus` 会把脚印放在校园范围中心；`here=lat,lng` 使用任意 WGS84 坐标。可选的 `acc` 是模拟精度（米）。`here=off` 会模拟远在校园之外。`fellows=clock,admin,two,three,campus` 只供单机预览多人脚印。这些参数只供本地试地图，正式使用时不要依赖它们。

### 更新校园数据

地图数据来自 OpenStreetMap，遵循 ODbL，页面右下角保留了 `© OpenStreetMap contributors` 署名。需要更新或替换学校时，先把目标范围导出为 OSM XML，再运行：

```bash
node scripts/import-osm-campus.mjs path/to/campus.osm.xml web/map/campus-data.js
```

转换脚本会以 OSM way `1323849877` 为当前校园边界，并用真实经纬度生成羊皮纸坐标，同时把 `minLon` / `maxLat` / `lonScale` / `scale` / `offset` 等投影参数写进 `campus-data.js`，供展开后的实时定位使用。若更换学校，需要在脚本开头同步修改校园 boundary way 以及四座可交互建筑的 way ID。这个取数思路与 Arnis 相同：读取 OSM 建筑、道路和地块数据，再转成目标场景需要的几何。

## 当前局限

- 当前校园图是构建时生成的 OpenStreetMap 离线快照，不会在运行时自动同步道路或建筑变化。
- 地图展开时仍会播放预设脚印显影动画，那只是开场效果。你自己的位置来自浏览器 Geolocation，需要安全上下文（HTTPS 或本机 `127.0.0.1`）并得到你的授权。
- 同一张已展开的地图可以把其他**主动加入**的浏览器足迹画在一起：对方也必须打开 `/map/`、写下誓词并授权（或使用调试坐标）。页面不会扫描 Wi-Fi、蓝牙、MAC、摄像头或附近未加入的设备。
- 共享足迹只留在运行 `riddle-web` 的这台机器的内存里，约 22 秒无心跳即消失，不写磁盘、不保存轨迹。要把页面给同一 Wi-Fi 的其他设备打开，需设置 `RIDDLE_WEB_BIND=0.0.0.0:9314`；用局域网 HTTP 地址时，对方浏览器往往仍无法使用真实 GPS。
- 露天区域可能获得较好的结果，楼内和楼群之间容易出现十几米乃至更大的漂移，因此无法保证校园内 3–5 米精度。地图用淡虚线圈表示这次定位的不确定范围，而不是一枚假装精确的针尖。
- 仅连接同一个 Wi-Fi 只能用于访问这台本地网页服务。普通网页无法由此获得其他客户端的物理位置。区域级自动定位仍需校园 AP 管理数据、Wi-Fi RTT、BLE 基站、二维码检查点或摄像头等额外设施与明确授权。
- 钟楼、行政楼、二号楼和三号楼由指定 OSM way ID 绑定；若重新导入的数据修改了这些 ID，需要同步更新 `scripts/import-osm-campus.mjs` 中的映射。
- Kimi 在地图模式下仅负责识别开合口令，不参与人员定位、路线推断或监控分析。

不要扫描或长期保存未授权设备的 MAC、影像或活动轨迹。若以后把足迹扩到公网，应为化名与坐标设置更严格的访问控制和自动过期。

## 页面

- 选择页：`/`
- 地图：`/map/`
- 日记：`/diary/`
- 左上角 ⌂ 返回选择；右上角 ◇ 全屏 / 长按重配密钥

## 动画灵感

地图显影和逐步脚印的视觉思路参考了 [icochi/The-Marauders-Map](https://github.com/icochi/The-Marauders-Map)（MIT License）。本项目针对触控手写、状态机和内置校园图重新实现。

校园几何数据：© [OpenStreetMap contributors](https://www.openstreetmap.org/copyright)，ODbL。
