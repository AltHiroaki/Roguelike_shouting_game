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
            Danmaku | ReelGun | Shower | Reflect | BigBoy | SmallBoy | BigCapacity | Shotgun => true,
            Hill | Rising | Impact | NoControl | Idaten | Cold | ThreeInOne | Poison | Ghost | Quick
            | TacReload | ExcDefense | Invisible | Emergency | Teleport | Thirst | Delay | Confidence
            | SelfRegen | BuildUp | TheWorld => false,
        }
    }

    #[rustfmt::skip]
    pub fn info(self) -> Info {
        use Category::*;
        let (name, title, category, merit, demerit, detail, tips) = match self {
            Ability::Hill => ("Hill", "吸血", Weapon, "命中でHP回復", "威力80%",
                "与えたダメージの一部だけHPを回復する。自分のHPが減っているほど、吸う量が増える。",
                "追い詰められてからが本番。逃げずに当て続けて、ひっくり返そう。"),
            Ability::Rising => ("Rising", "加速弾", Weapon, "飛ぶほど加速・威力上昇", "撃った直後は威力50%",
                "弾が飛びながら加速し、遠くの相手ほど大きなダメージになる。",
                "離れて戦うほど強い。近づかれたら、まず距離を取り直そう。"),
            Ability::Impact => ("Impact", "爆裂砲", Weapon, "威力1.6倍 壁で爆発", "連射低下 リロード1.5倍",
                "弾が壁に当たると爆発し、周りの相手を巻き込む。命中した相手は吹き飛ぶ。",
                "直接狙うだけでなく、相手のそばの壁も狙おう。壁の裏にも爆風が届く。"),
            Ability::Danmaku => ("Danmaku", "弾幕", Weapon, "扇の5発 最後は全方位", "威力70% リロード1.3倍",
                "扇状に5発を撃つ。弾倉の最後の1発を撃つと、全方位にも弾が飛び散る。",
                "最後の1発を残して近づき、逃げ場のない弾幕を浴びせよう。"),
            Ability::ReelGun => ("Reel Gun", "3点バースト", Weapon, "3連射 3発目は威力2倍", "威力70% リロード1.3倍",
                "1回の射撃で3発を続けて撃つ。最後の3発目は威力が2倍になる。",
                "撃っている間も狙いは動かせる。3発目を当てるつもりで追いかけよう。"),
            Ability::Shower => ("Shower", "機雷シャワー", Weapon, "弾が空中に残る", "威力80% リロード1.5倍",
                "8発の弾をばらまく。弾は減速して、3秒間その場に残る。",
                "通り道をふさいで、相手の動きを縛ろう。自分は触れても平気。"),
            Ability::Reflect => ("Reflect", "反射", Weapon, "反射+2 跳ねるたび威力1.5倍", "リロード1.2倍",
                "弾が壁で跳ね返り、そのたびに威力が上がる。",
                "直接撃つより、壁を使った方が強い。跳ね返る角度を覚えよう。"),
            Ability::NoControl => ("No Control", "制御不能", Weapon, "壁で3つに分裂 反射+3", "リロード1.3倍 自分にも当たる",
                "弾が最初の壁で3つに分裂し、でたらめな方向に跳ね回る。",
                "狭い場所ほど弾が増えて危険になる。撃ったらすぐに離れよう。"),
            Ability::Idaten => ("Idaten", "韋駄天", Body, "走るほど加速 最高速で威力1.3倍", "HP20%減",
                "走り続けると、1秒で1.7倍の速さになる。最高速の間は弾の威力も上がる。",
                "止まると元の速さに戻る。大きく回り込みながら撃とう。"),
            Ability::Cold => ("Cold", "冷却弾", Weapon, "命中で減速 3発で凍結", "リロード1.1倍",
                "当てると相手が遅くなり、続けて3発当てると凍って動けなくなる。",
                "2発当てたら勝負どころ。凍った相手に残りの弾をたたき込もう。"),
            Ability::ThreeInOne => ("3 in 1", "三位一体", Weapon, "3種類の弾が順番に出る", "リロード1.5倍",
                "撃つたびに、3方向に広がる弾、2倍速い弾、威力1.5倍の大玉の順で変わる。",
                "次に出る弾を数えておこう。大玉は相手のガードが切れた隙に。"),
            Ability::Poison => ("Poison", "毒", Weapon, "毒が長く続き、重なる", "威力85%",
                "当てると6秒続く毒になり、5つまで重なる。毒はガードすると治る。",
                "相手は毒を治すためにガードを使いたくなる。使った後の隙を狙おう。"),
            Ability::Ghost => ("Ghost", "ゴースト", Weapon, "壁を貫通 抜けると威力1.5倍", "威力80% リロード1.25倍",
                "弾が壁をすり抜ける。壁を抜けた弾は威力が上がる。",
                "壁越しに撃つほど強い。自分だけが撃てる位置を取り続けよう。"),
            Ability::Quick => ("Quick", "クイック", Weapon, "撃ちながら自動で装填", "まとめて装填できない",
                "リロードで手が止まらず、弾が1発ずつ自動で補充される。",
                "撃ち切っても、すぐに次の1発が入る。絶え間なく攻めよう。"),
            Ability::BigBoy => ("Big Boy", "巨大化", Body, "HP1.5倍 弾の大きさ2倍", "体の大きさ1.5倍",
                "体が大きくなってHPが増え、撃つ弾も大きくなる。",
                "弾が大きいので、少し外れても当たる。正面から押していこう。"),
            Ability::SmallBoy => ("Small Boy", "小型化", Body, "体が半分 かすると弾を補充", "HP25%減",
                "弾がすぐそばをかすめるたびに、弾が1発増える。リロード中なら早く終わる。",
                "逃げ回るより、ぎりぎりで避ける方が強い。操作に自信のある人向け。"),
            Ability::TacReload => ("Tac. Reload", "戦術リロード", Skill, "ガードで全弾回復 次が威力2倍", "ガード間隔+1秒",
                "ガードした瞬間に弾が満タンになり、次の1発の威力が2倍になる。",
                "撃ち切る、ガード、強い1発、の流れを作ろう。"),
            Ability::ExcDefense => ("Exc. Defense", "専守防衛", Skill, "ガードで弾をはね返す", "なし",
                "ガード中に当たった弾を、相手に向けてはね返す。",
                "相手が撃ち込んできた瞬間が攻めどき。弾の多い相手ほどよく刺さる。"),
            Ability::Invisible => ("Invisible", "透明化", Skill, "ガードで透明 奇襲は威力1.5倍", "ガード間隔+2秒",
                "撃つまで最大3秒間、姿が消えて足も速くなる。姿を現す1発は威力が上がる。",
                "回り込んでから撃つか、逃げるのに使うか。相手は勘で撃つしかない。"),
            Ability::Emergency => ("Emergency", "緊急防御", Passive, "一度だけ倒れずに耐える", "なし",
                "倒れる攻撃を受けても、HP1で踏みとどまって自動でガードする。ラウンドに1回。",
                "勝ったと思った相手の隙を突こう。"),
            Ability::Teleport => ("Teleport", "テレポート", Skill, "ガードでワープ 元の場所が爆発", "ガード間隔+1秒",
                "ガードすると狙った方向へワープし、元いた場所が爆発する。壁も抜けられる。",
                "引きつけてから飛ぼう。追ってきた相手を爆発に巻き込める。"),
            Ability::Thirst => ("Thirst", "渇望", Passive, "当てるほど加速", "なし",
                "弾を当てるたびに、移動とリロードが10%ずつ速くなる。5回まで重なり、3秒当てないと切れる。",
                "最初の1発を当てたら、休まずに追い詰めよう。"),
            Ability::Delay => ("Delay", "ディレイ", Passive, "ダメージ後払い 当てると軽減", "なし",
                "受けたダメージは少しずつHPから減る。減り切る前に弾を当てると、残りの一部が消える。",
                "撃たれたら、すぐに撃ち返そう。攻め続けるほど傷は浅くなる。"),
            Ability::Confidence => ("Confidence", "自信過剰", Passive, "無傷なら威力1.4倍", "強気の間は被ダメージ1.3倍",
                "4秒間ダメージを受けていなければ強気になり、威力が上がる。撃たれると強気が消える。",
                "先に当てた方が勝つ。ガードで防いだ弾では、強気は消えない。"),
            Ability::BigCapacity => ("Big Capacity", "大容量", Weapon, "弾数+4 撃つほど威力上昇", "なし",
                "装弾数が増える。リロードするまで、1発撃つごとに威力が8%ずつ上がる。",
                "こまめなリロードは損。最後の数発をしっかり当てよう。"),
            Ability::Shotgun => ("Shotgun", "ショットガン", Weapon, "14発の散弾 相手を押し返す", "射程がとても短い",
                "近くにいる相手へ大量の弾を浴びせて押し返す。撃った自分も反動で後ろに下がる。",
                "反動は移動にも使える。近づいて撃ち、すぐに離れよう。"),
            Ability::SelfRegen => ("Self Regen", "自己再生", Skill, "ガードで回復の陣を置く", "ガード間隔+2秒",
                "ガードした場所に4秒間、回復の陣が残る。中にいる間はHPが回復する。",
                "陣にこもると狙われる。壁の裏など、撃たれにくい場所で使おう。"),
            Ability::BuildUp => ("Build Up", "ビルドアップ", Passive, "止まると攻守が上がる", "移動速度15%減",
                "立ち止まると構えて、威力が1.4倍、受けるダメージが4割減る。動くと解ける。",
                "避ける、構えて撃つ、を切り替えよう。撃ち合いなら負けない。"),
            Ability::TheWorld => ("The World", "“世界”", Skill, "ガードで時間を止める", "ガード間隔+1秒",
                "1.5秒間、相手とすべての弾が止まり、自分だけが動ける。撃った弾は、時が動き出すと飛んでいく。",
                "止めている間に回り込んで撃とう。目の前の弾から逃げるのにも使える。"),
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
