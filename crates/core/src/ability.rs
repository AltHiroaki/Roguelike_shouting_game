//! ラウンドの敗者が選ぶ能力カード。
//!
//! 能力を増やすときは [`Ability`] に項目を足し、[`Ability::info`] に説明を、
//! [`crate::stats::Stats::apply`] に効果を書く(どちらも書き忘れるとコンパイルエラーになる)。

macro_rules! abilities {
    ($($name:ident),* $(,)?) => {
        #[derive(Clone, Copy, Debug, PartialEq, Eq)]
        #[repr(u8)]
        pub enum Ability { $($name),* }
        impl Ability {
            pub const ALL: &'static [Ability] = &[$(Ability::$name),*];
        }
    };
}

abilities! {
    Hill, Rising, Impact, Danmaku, ReelGun, Shower, Reflect, NoControl, Idaten, Cold,
    ThreeInOne, Poison, Ghost, Quick, BigBoy, SmallBoy, TacReload, ExcDefense, Invisible,
    Emergency, Teleport, Thirst, Delay, Confidence, BigCapacity, Shotgun, SelfRegen, BuildUp,
    TheWorld,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Category {
    /// 弾や武器の性能を変える
    Weapon,
    /// 体の大きさや速さを変える
    Body,
    /// ガードした瞬間などに発動する
    Skill,
    /// 持っているだけで働く
    Passive,
}

impl Category {
    pub fn name(self) -> &'static str {
        match self {
            Category::Weapon => "武器",
            Category::Body => "肉体",
            Category::Skill => "スキル",
            Category::Passive => "パッシブ",
        }
    }
}

pub struct Info {
    pub name: &'static str,
    pub title: &'static str,
    pub category: Category,
    pub merit: &'static str,
    pub demerit: &'static str,
    pub detail: &'static str,
    pub tips: &'static str,
}

impl Ability {
    /// 重ねて取っても意味がない能力は、持っている間は候補に出さない
    pub fn stackable(self) -> bool {
        use Ability::*;
        match self {
            Hill | Cold | Ghost | TacReload | ExcDefense | Invisible | Emergency | Teleport
            | Thirst | Delay | Confidence | SelfRegen | TheWorld => false,
            Rising | Impact | Danmaku | ReelGun | Shower | Reflect | NoControl | Idaten
            | ThreeInOne | Poison | Quick | BigBoy | SmallBoy | BigCapacity | Shotgun | BuildUp => true,
        }
    }

    #[rustfmt::skip]
    pub fn info(self) -> Info {
        use Category::*;
        let (name, title, category, merit, demerit, detail, tips) = match self {
            Ability::Hill => ("Hill", "吸血", Weapon, "命中でHP回復", "威力80%",
                "弾が命中するたびに、与えるはずのダメージの半分だけHPを回復する。",
                "一撃の重さより手数を優先しよう。消耗戦に持ち込めば競り勝てる。"),
            Ability::Rising => ("Rising", "高速弾", Weapon, "弾速2倍", "威力70%",
                "弾速が倍になり、見てから避けるのが難しくなる。",
                "遠距離からの狙撃に最適。威力が下がる分、当て続ける腕が問われる。"),
            Ability::Impact => ("Impact", "高威力砲", Weapon, "威力1.6倍 弾速2倍", "連射低下 リロード1.5倍",
                "単発の火力が大きく上がるが、連射が効かなくなる。",
                "無駄撃ちは厳禁。相手のガードが切れた隙を狙おう。"),
            Ability::Danmaku => ("Danmaku", "弾幕", Weapon, "弾数+4の扇撃ち", "威力80% リロード1.3倍",
                "扇状に5発の弾を同時に発射する。",
                "「面」で制圧できる。移動先を予測して撃ち、逃げ道を狭めよう。"),
            Ability::ReelGun => ("Reel Gun", "3点バースト", Weapon, "1回で3連射", "威力90% リロード1.3倍",
                "1回の射撃で3発を続けて撃つ。拡散系の能力とも重複する。",
                "中距離で全弾当てれば致命傷になる。残弾の管理に注意。"),
            Ability::Shower => ("Shower", "シャワー", Weapon, "弾数+14の乱射", "威力30% リロード1.5倍",
                "広い範囲に、速さのばらついた弾をまき散らす。",
                "狙いが甘くても当たる。HillやPoisonと相性が抜群。"),
            Ability::Reflect => ("Reflect", "反射", Weapon, "反射+2 威力1.1倍", "リロード1.2倍",
                "弾が壁で跳ね返るようになり、威力も少し上がる。",
                "壁の裏に隠れた相手を、反射を使って一方的に攻撃しよう。"),
            Ability::NoControl => ("No Control", "制御不能", Weapon, "反射+5 弾速1.2倍", "リロード1.3倍",
                "反射回数が大きく増え、弾も速くなる。自分に当たる危険もある。",
                "狭い通路に撃ち込めば弾幕地獄を作り出せる。"),
            Ability::Idaten => ("Idaten", "韋駄天", Body, "移動・弾速1.5倍", "HP25%減 威力80%",
                "移動と弾が大幅に速くなるが、撃たれ弱くなる。",
                "常に動き回り、相手の死角を取り続けよう。"),
            Ability::Cold => ("Cold", "冷却弾", Weapon, "命中で相手の速度半減", "リロード1.25倍",
                "命中した相手の移動速度を3秒間、半分にする。",
                "初弾を当てれば相手は避けにくくなる。次の弾につなげよう。"),
            Ability::ThreeInOne => ("3 in 1", "三位一体", Weapon, "威力・弾速1.4倍", "弾数-2 リロード1.5倍",
                "威力と弾速がまとめて上がるが、装弾数が減る。",
                "Big Capacityで弾数を補うか、リロードの隙を埋める能力と合わせよう。"),
            Ability::Poison => ("Poison", "毒", Weapon, "命中で毒が蓄積", "威力60% リロード1.25倍",
                "当てるほど毒が4つまで重なり、2秒間の継続ダメージが増えていく。",
                "Showerなどで一気に毒をためる戦法が強力。"),
            Ability::Ghost => ("Ghost", "ゴースト", Weapon, "撃った直後は壁を貫通", "リロード1.25倍",
                "発射直後の短い間、弾が壁をすり抜ける。",
                "壁を挟んだにらみ合いを打ち破れる。"),
            Ability::Quick => ("Quick", "クイック", Weapon, "リロード時間半減", "なし",
                "リロードにかかる時間が半分になる。",
                "地味だが強力。装弾数の少ない高火力武器の弱点を消せる。"),
            Ability::BigBoy => ("Big Boy", "巨大化", Body, "HP1.5倍", "体の大きさ1.5倍",
                "HPが増えるが、体も大きくなり弾に当たりやすくなる。",
                "Build Upと合わせれば、要塞のような耐久力になる。"),
            Ability::SmallBoy => ("Small Boy", "小型化", Body, "体が半分 速度1.3倍", "HP25%減",
                "HPが減る代わりに、小さく素早くなる。",
                "弾幕のすき間をすり抜けられる。操作に自信のある人向け。"),
            Ability::TacReload => ("Tac. Reload", "戦術リロード", Skill, "ガードで弾を全回復", "ガード間隔+1秒",
                "ガードした瞬間に弾が満タンになる。リロード中でも有効。",
                "撃ち切る、ガード、すぐ撃つ、の流れを作れる。"),
            Ability::ExcDefense => ("Exc. Defense", "専守防衛", Skill, "2秒後に再ガード HP1.2倍", "ガード間隔+2秒",
                "ガードの2秒後に、もう一度自動でガードする。",
                "Poisonなどでリードを奪ってから守ると強い。"),
            Ability::Invisible => ("Invisible", "透明化", Skill, "ガードで姿を消す", "ガード間隔+2秒",
                "ガードした瞬間から1.5秒間、相手から見えなくなる。",
                "奇襲にも逃走にも使える。相手は勘で撃つしかない。"),
            Ability::Emergency => ("Emergency", "緊急防御", Skill, "弾切れで自動ガード", "なし",
                "弾を撃ち切った瞬間、待ち時間に関係なくガードする。ガード時に発動する能力は、待ち時間が終わっているときだけ働く。",
                "リロード中の無防備な時間をカバーできる。"),
            Ability::Teleport => ("Teleport", "テレポート", Skill, "ガードで瞬間移動", "ガード間隔+1秒",
                "ガードした瞬間、狙っている方向へワープする。壁も抜けられる。",
                "背後を取るのにも、囲まれたときの脱出にも使える。"),
            Ability::Thirst => ("Thirst", "渇望", Passive, "命中で加速", "なし",
                "弾を当てると3秒間、移動速度が1.5倍になる。",
                "逃げる相手を追い詰めたい人向け。"),
            Ability::Delay => ("Delay", "ディレイ", Passive, "ダメージを分散", "なし",
                "受けたダメージが、時間をかけて少しずつ減るようになる。",
                "即死級の攻撃も耐えられる。HPが尽きる前に倒し切ろう。"),
            Ability::Confidence => ("Confidence", "自信過剰", Passive, "命中でHP2倍", "終了時にHPが半分",
                "弾を当てるとHPが2倍になり、1.5秒間当てられないと半分に減る。",
                "攻め続ける限り撃たれ強い。手が止まると一気に弱くなる。"),
            Ability::BigCapacity => ("Big Capacity", "大容量", Weapon, "弾数+3 リロード0.9倍", "なし",
                "装弾数が増え、リロードも少し速くなる。",
                "どんな武器と組み合わせても腐らない、安定の選択肢。"),
            Ability::Shotgun => ("Shotgun", "ショットガン", Weapon, "弾数+20", "射程がとても短い",
                "射程は短いが、すさまじい密度の弾を撃つ。",
                "接近戦では最強。TeleportやInvisibleで近づこう。"),
            Ability::SelfRegen => ("Self Regen", "自己再生", Skill, "ガードでHP25%回復", "ガード間隔+2秒",
                "ガードするたびにHPを回復する。",
                "傷ついたら逃げて、ガードを繰り返して立て直そう。"),
            Ability::BuildUp => ("Build Up", "ビルドアップ", Passive, "威力1.2倍 被ダメージ20%減", "移動速度30%減",
                "足が遅くなる代わりに、攻撃力と防御力が上がる。",
                "正面からの撃ち合いに特化。避けるより殴り合おう。"),
            Ability::TheWorld => ("The World", "“世界”", Skill, "ガードで周囲の敵弾を消去", "なし",
                "ガードした瞬間、周囲の敵の弾を消し去る。",
                "ShowerやDanmakuへの完全なカウンターになる。"),
        };
        Info { name, title, category, merit, demerit, detail, tips }
    }
}

/// 1試合で持てる能力の列。毎フレーム複製されるので固定長にしている。
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Loadout {
    items: [Option<Ability>; Loadout::CAP],
}

impl Loadout {
    pub const CAP: usize = 8;

    pub fn push(&mut self, a: Ability) {
        if let Some(slot) = self.items.iter_mut().find(|s| s.is_none()) {
            *slot = Some(a);
        }
    }
    pub fn iter(&self) -> impl Iterator<Item = Ability> + '_ {
        self.items.iter().flatten().copied()
    }
    pub fn has(&self, a: Ability) -> bool {
        self.iter().any(|x| x == a)
    }
    pub fn len(&self) -> usize {
        self.iter().count()
    }
    pub fn is_empty(&self) -> bool {
        self.len() == 0
    }
}
