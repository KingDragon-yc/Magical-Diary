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

地图按武汉市第六中学（湖北省武汉市江岸区球场路 64 号）的校区轮廓绘制为内置 SVG，加载和显影都不请求第三方地图服务，断网时也能正常展示。旧版保存的高德 Key 会继续保留，留待以后扩展“更换学校 / 生成其他地点地图”时使用。

校园图依据卫星图重新勾勒，标出了钟楼、行政楼、二号楼、三号楼、操场、教学楼和出入口。地图展开后可轻点前四座建筑的轮廓，单独放大查看建筑形状；点 `×` 或详情页空白处返回校园全图。透明热区只覆盖建筑本身，其余纸面仍可继续手写封印语。

## 页面

- 选择页：`/`
- 地图：`/map/`
- 日记：`/diary/`
- 左上角 ⌂ 返回选择；右上角 ◇ 全屏 / 长按重配密钥

## 动画灵感

地图显影和逐步脚印的视觉思路参考了 [icochi/The-Marauders-Map](https://github.com/icochi/The-Marauders-Map)（MIT License）。本项目针对触控手写、状态机和内置校园图重新实现。
