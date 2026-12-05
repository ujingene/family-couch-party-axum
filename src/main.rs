use axum::{
    extract::{
        ws::{Message, WebSocket, WebSocketUpgrade},
        State,
    },
    response::{Html, IntoResponse},
    routing::get,
    Router,
};
use serde::{Deserialize, Serialize};
use std::{
    collections::HashMap,
    net::UdpSocket,
    sync::{Arc, Mutex},
};
use tokio::sync::broadcast;

#[derive(Clone, Serialize, Deserialize, Debug)]
#[serde(tag = "type")]
enum ClientMsg {
    Join { name: String },
    SetMode { mode: String }, // "QUIZ" | "CHARADES" | "DRAW" | "IMPOSTOR" | "WAVELENGTH" | "EMOJI"
    SubmitAnswer { name: String, choice: usize },
    SubmitSlider { name: String, value: i32 },
    SubmitEmojiStory { name: String, story: String },
    ClearAnswer { name: String },
    DrawStroke { x0: f32, y0: f32, x1: f32, y1: f32, color: String, size: f32 },
    ClearCanvas,
    NextQuestion,
    PrevQuestion,
    ForceReveal,
    ShowScoreboard,
    ResetGame,
}

#[derive(Clone, Serialize, Debug)]
struct Player {
    name: String,
    score: u32,
    streak: u32,
    last_choice: Option<usize>,
    last_slider: Option<i32>,
    last_story: Option<String>,
    last_correct: Option<bool>,
    last_points_earned: u32,
}

#[derive(Clone, Serialize, Debug)]
struct Question {
    category: String,
    prompt: String,
    options: Vec<String>,
    correct_index: usize,
    fun_fact: String,
}

#[derive(Clone, Serialize, Debug)]
struct CharadePrompt {
    category: String,
    secret_title: String,
    acting_tip: String,
    options: Vec<String>,
    correct_index: usize,
}

#[derive(Clone, Serialize, Debug)]
struct DrawPrompt {
    category: String,
    secret_word: String,
    options: Vec<String>,
    correct_index: usize,
}

#[derive(Clone, Serialize, Debug)]
struct ImpostorRound {
    category: String,
    secret_word: String,
    hint: String,
}

#[derive(Clone, Serialize, Debug)]
struct WavelengthRound {
    category: String,
    left_label: String,
    right_label: String,
    target: i32, // 10..=90
}

#[derive(Clone, Serialize, Debug)]
struct EmojiPrompt {
    category: String,
    prompt: String,
}

#[derive(Clone, Serialize, Debug)]
struct EmojiSubmission {
    author: String,
    story: String,
    votes: u32,
}

#[derive(Clone, Serialize, Debug)]
struct GameState {
    mode: String,
    phase: String, // "LOBBY" | "PLAYING" | "VOTING" | "REVEAL" | "SCOREBOARD"
    players: HashMap<String, Player>,
    player_order: Vec<String>,
    active_player: Option<String>, // Actor, Artist, Clue Giver, or Impostor
    impostor_clue_index: usize,
    current_question: Option<Question>,
    current_charade: Option<CharadePrompt>,
    current_draw: Option<DrawPrompt>,
    current_impostor: Option<ImpostorRound>,
    current_wavelength: Option<WavelengthRound>,
    current_emoji_prompt: Option<EmojiPrompt>,
    emoji_submissions: Vec<EmojiSubmission>,
    question_index: usize,
    total_questions: usize,
}

struct AppState {
    game: Mutex<GameState>,
    tx: broadcast::Sender<String>,
    questions: Vec<Question>,
    charades: Vec<CharadePrompt>,
    draws: Vec<DrawPrompt>,
    impostors: Vec<ImpostorRound>,
    wavelengths: Vec<WavelengthRound>,
    emojis: Vec<EmojiPrompt>,
}

fn get_local_ip() -> String {
    UdpSocket::bind("0.0.0.0:0")
        .and_then(|s| {
            s.connect("8.8.8.8:80")?;
            s.local_addr()
        })
        .map(|addr| addr.ip().to_string())
        .unwrap_or_else(|_| "localhost".to_string())
}

fn build_family_questions() -> Vec<Question> {
    vec![
        Question {
            category: "✝️ Bible Heroes".into(),
            prompt: "Who built a giant boat (ark) to save his family and two of every animal?".into(),
            options: vec!["🦁 Daniel".into(), "🚢 Noah".into(), "👑 King David".into(), "🌊 Moses".into()],
            correct_index: 1,
            fun_fact: "After the rain stopped, God put a colorful rainbow in the sky as a promise!".into(),
        },
        Question {
            category: "✝️ Bible Stories".into(),
            prompt: "How many smooth stones did young David pick up before facing Goliath?".into(),
            options: vec!["1️⃣ One stone".into(), "3️⃣ Three stones".into(), "5️⃣ Five stones".into(), "🔟 Ten stones".into()],
            correct_index: 2,
            fun_fact: "David picked 5 smooth stones from the stream—and needed only 1 with God's help!".into(),
        },
        Question {
            category: "✝️ Jesus' Miracles".into(),
            prompt: "What small lunch did a boy share with Jesus to feed over 5,000 hungry people?".into(),
            options: vec!["🍎 5 Apples & 2 Bananas".into(), "🍞 5 Loaves & 2 Fish".into(), "🥛 3 Cups of Milk & Honey".into(), "🍇 7 Grapes & 1 Bread".into()],
            correct_index: 1,
            fun_fact: "Everyone ate until they were full, and there were 12 baskets of leftovers!".into(),
        },
        Question {
            category: "✝️ Bible Heroes".into(),
            prompt: "Which prophet was swallowed by a giant fish when he tried to run away from Nineveh?".into(),
            options: vec!["🐋 Jonah".into(), "🔥 Elijah".into(), "📜 Samuel".into(), "🌾 Ruth".into()],
            correct_index: 0,
            fun_fact: "Jonah prayed inside the big fish for 3 days, and God gave him a second chance!".into(),
        },
        Question {
            category: "✝️ Bible Heroes".into(),
            prompt: "Who was thrown into a den of hungry lions, and God sent an angel to shut their mouths?".into(),
            options: vec!["🧥 Joseph".into(), "🦁 Daniel".into(), "🎺 Joshua".into(), "🎣 Peter".into()],
            correct_index: 1,
            fun_fact: "Daniel prayed to God three times every day—even when the king made a rule against it!".into(),
        },
        Question {
            category: "✝️ Bible Stories".into(),
            prompt: "What special gift did Jacob give his favorite son Joseph?".into(),
            options: vec!["🗡️ A golden sword".into(), "🌈 A colorful coat".into(), "🐪 A fast white camel".into(), "👑 A silver crown".into()],
            correct_index: 1,
            fun_fact: "Even through hard times in Egypt, Joseph forgave his brothers and saved his family!".into(),
        },
        Question {
            category: "✝️ Bible Heroes".into(),
            prompt: "How many times did Joshua and the Israelites march around Jericho on the 7th day?".into(),
            options: vec!["2️⃣ Two times".into(), "5️⃣ Five times".into(), "7️⃣ Seven times".into(), "🔟 Ten times".into()],
            correct_index: 2,
            fun_fact: "When the priests blew the trumpets and the people shouted, the thick walls fell flat!".into(),
        },
        Question {
            category: "✝️ Jesus' Life".into(),
            prompt: "In which little town was baby Jesus born and laid in a manger?".into(),
            options: vec!["⭐ Bethlehem".into(), "🏛️ Jerusalem".into(), "🌊 Galilee".into(), "🌴 Jericho".into()],
            correct_index: 0,
            fun_fact: "A bright star guided the Wise Men all the way to see baby Jesus!".into(),
        },
        Question {
            category: "✝️ Bible Stories".into(),
            prompt: "Who climbed up a sycamore tree because he was too short to see Jesus over the crowd?".into(),
            options: vec!["🌳 Zacchaeus".into(), "⛵ Andrew".into(), "🐑 Abel".into(), "🪨 Simon".into()],
            correct_index: 0,
            fun_fact: "Jesus looked up, called Zacchaeus by name, and went to his house for dinner!".into(),
        },
        Question {
            category: "🇰🇪 Kenyan Pride".into(),
            prompt: "What are the 4 colors on the Kenyan flag?".into(),
            options: vec!["Black, Red, Green & White".into(), "Blue, Yellow, Red & White".into(), "Green, Gold, Black & Orange".into(), "Red, White, Blue & Purple".into()],
            correct_index: 0,
            fun_fact: "Black stands for the people, Red for freedom, Green for our land, and White for peace!".into(),
        },
        Question {
            category: "🦁 Safari & Wildlife".into(),
            prompt: "Which tall Kenyan animal has a super long purple-black tongue?".into(),
            options: vec!["🐘 Elephant".into(), "🦓 Zebra".into(), "🦒 Giraffe".into(), "🦛 Hippo".into()],
            correct_index: 2,
            fun_fact: "A giraffe's tongue is almost 50 cm long so it can reach yummy acacia leaves!".into(),
        },
        Question {
            category: "🇰🇪 Kenyan History".into(),
            prompt: "Who was Kenya's very first President after independence in 1963?".into(),
            options: vec!["Mzee Jomo Kenyatta".into(), "Wangari Maathai".into(), "Eliud Kipchoge".into(), "Dedan Kimathi".into()],
            correct_index: 0,
            fun_fact: "Kenya celebrates Jamhuri Day every December 12th to remember becoming a republic!".into(),
        },
        Question {
            category: "🇰🇪 Kenyan Heroes".into(),
            prompt: "Which famous Kenyan heroine won the Nobel Peace Prize for planting millions of trees?".into(),
            options: vec!["🌳 Prof. Wangari Maathai".into(), "🏃‍♀️ Faith Kipyegon".into(), "🦁 Mekatilili wa Menza".into(), "🏔️ Mount Kenya".into()],
            correct_index: 0,
            fun_fact: "She started the Green Belt Movement and taught us that even small actions grow big!".into(),
        },
        Question {
            category: "🦁 Safari & Wildlife".into(),
            prompt: "In Swahili, what do we call a 'Simba'?".into(),
            options: vec!["🐆 Leopard".into(), "🦁 Lion".into(), "🐘 Elephant".into(), "🦏 Rhino".into()],
            correct_index: 1,
            fun_fact: "A lion's roar can be heard from up to 8 kilometers away across the savannah!".into(),
        },
        Question {
            category: "🇰🇪 Kenyan Geography".into(),
            prompt: "What is the name of the highest mountain in Kenya?".into(),
            options: vec!["🏔️ Mount Elgon".into(), "⛰️ Longonot".into(), "🏔️ Mount Kenya".into(), "🌋 Menengai".into()],
            correct_index: 2,
            fun_fact: "Even though Mount Kenya is right on the equator, its peaks are so high they have snow!".into(),
        },
        Question {
            category: "🇰🇪 Kenyan Pride".into(),
            prompt: "What does our national motto 'Harambee' mean?".into(),
            options: vec!["🤝 Let's all pull together".into(), "☀️ Good morning friend".into(), "🏃 Run very fast".into(), "🎶 Sing a happy song".into()],
            correct_index: 0,
            fun_fact: "You can spot 'HARAMBEE' written right on the Kenyan Coat of Arms!".into(),
        },
        Question {
            category: "🦁 Safari & Wildlife".into(),
            prompt: "Which pink birds gather by the thousands at lakes in Kenya's Rift Valley?".into(),
            options: vec!["🦅 Eagles".into(), "🦩 Flamingos".into(), "🦉 Owls".into(), "🦆 Ducks".into()],
            correct_index: 1,
            fun_fact: "Flamingos get their bright pink color from the tiny shrimp and algae they eat!".into(),
        },
        Question {
            category: "🇰🇪 Kenyan History".into(),
            prompt: "Which coastal Kenyan city is famous for Fort Jesus and white sandy beaches?".into(),
            options: vec!["🏙️ Nairobi".into(), "🐟 Kisumu".into(), "🏖️ Mombasa".into(), "🌾 Nakuru".into()],
            correct_index: 2,
            fun_fact: "Mombasa is an island city connected to the mainland by bridges, ferries, and the SGR train!".into(),
        },
        Question {
            category: "👨‍👩‍👧‍👦 Family Favorites".into(),
            prompt: "Which yummy Kenyan snack is triangle-shaped and filled with meat or ndengu?".into(),
            options: vec!["🍩 Mandazi".into(), "🥟 Samosa".into(), "🥞 Chapati".into(), "🌽 Mahindi Choma".into()],
            correct_index: 1,
            fun_fact: "Samosas are a favorite treat across Kenya—especially dipped in fresh kachumbari!".into(),
        },
        Question {
            category: "🧩 Family Riddle".into(),
            prompt: "I have hands and a face, but I have no arms or legs. What am I?".into(),
            options: vec!["🧸 A Teddy Bear".into(), "⏰ A Clock".into(), "🪞 A Mirror".into(), "🤖 A Robot".into()],
            correct_index: 1,
            fun_fact: "A clock's big hand and little hand point to the hours and minutes all day long!".into(),
        },
        Question {
            category: "🧩 Family Riddle".into(),
            prompt: "What gets wetter and wetter the more it dries?".into(),
            options: vec!["🧽 A Sponge".into(), "🛁 A Towel".into(), "☔ An Umbrella".into(), "☁️ A Rain Cloud".into()],
            correct_index: 1,
            fun_fact: "Every time you dry off after a bath, your towel soaks up all the water!".into(),
        },
        Question {
            category: "🌍 Amazing World".into(),
            prompt: "Which animal is the ONLY mammal that can truly fly?".into(),
            options: vec!["🦇 A Bat".into(), "🐿️ A Flying Squirrel".into(), "🐧 A Penguin".into(), "🦩 A Flamingo".into()],
            correct_index: 0,
            fun_fact: "Bats use echoes (echolocation) to navigate and find insects in the dark!".into(),
        },
        Question {
            category: "🧩 Family Riddle".into(),
            prompt: "What has keys that open no locks, space with no room, and lets you enter without going inside?".into(),
            options: vec!["🎹 A Piano".into(), "💻 Dad's Laptop Keyboard".into(), "🚗 A Car".into(), "📦 A Treasure Box".into()],
            correct_index: 1,
            fun_fact: "It has Keys, a Spacebar, and an Enter key—and it's running our quiz right now!".into(),
        },
        Question {
            category: "👨‍👩‍👧‍👦 Family Favorites".into(),
            prompt: "What sweet, fluffy Kenyan treat is shaped like a triangle or circle and eaten with chai?".into(),
            options: vec!["🍩 Mandazi".into(), "🍚 Pilau".into(), "🥬 Sukuma Wiki".into(), "🍌 Ndizi".into()],
            correct_index: 0,
            fun_fact: "Mandazi often has a hint of cardamom (iliki) or coconut milk that makes it smell amazing!".into(),
        },
        Question {
            category: "🧩 Family Riddle".into(),
            prompt: "What has to be broken before you can use it?".into(),
            options: vec!["🥚 An Egg".into(), "📱 A Phone".into(), "👟 A Shoe".into(), "🚲 A Bicycle".into()],
            correct_index: 0,
            fun_fact: "Whether scrambled, boiled, or fried, every egg starts with a crack!".into(),
        },
    ]
}

fn build_charade_prompts() -> Vec<CharadePrompt> {
    vec![
        CharadePrompt {
            category: "🦁 Safari Animal".into(),
            secret_title: "🐘 An Elephant".into(),
            acting_tip: "Swing one arm like a long trunk and stomp your heavy feet (no talking!).".into(),
            options: vec!["🦁 A Lion".into(), "🐘 An Elephant".into(), "🐒 A Monkey".into(), "🐍 A Snake".into()],
            correct_index: 1,
        },
        CharadePrompt {
            category: "✝️ Bible Action".into(),
            secret_title: "🪨 David & Goliath".into(),
            acting_tip: "Pretend to spin a slingshot above your head, throw a stone, and fall down like a giant!".into(),
            options: vec!["🚢 Noah Building the Ark".into(), "🪨 David & Goliath".into(), "🌳 Zacchaeus Climbing a Tree".into(), "🐋 Jonah & the Big Fish".into()],
            correct_index: 1,
        },
        CharadePrompt {
            category: "🦁 Safari Animal".into(),
            secret_title: "🦒 A Tall Giraffe".into(),
            acting_tip: "Stretch your neck super high and munch leaves from the top of a tree!".into(),
            options: vec!["🦒 A Tall Giraffe".into(), "🦛 A Swimming Hippo".into(), "🦓 A Running Zebra".into(), "🐊 A Crocodile".into()],
            correct_index: 0,
        },
        CharadePrompt {
            category: "✝️ Bible Action".into(),
            secret_title: "🚢 Noah Building the Ark".into(),
            acting_tip: "Pretend to saw wood, hammer nails, and wave animals onto a big boat!".into(),
            options: vec!["🍞 Feeding 5,000 People".into(), "🎺 Marching Around Jericho".into(), "🚢 Noah Building the Ark".into(), "👑 King Solomon".into()],
            correct_index: 2,
        },
        CharadePrompt {
            category: "🦁 Safari Animal".into(),
            secret_title: "🐒 A Cheeky Monkey".into(),
            acting_tip: "Scratch under your arms, peel an imaginary banana, and hop around!".into(),
            options: vec!["🦅 A Flying Eagle".into(), "🐢 A Slow Tortoise".into(), "🐒 A Cheeky Monkey".into(), "🦏 A Charging Rhino".into()],
            correct_index: 2,
        },
        CharadePrompt {
            category: "✝️ Bible Action".into(),
            secret_title: "🌳 Zacchaeus Climbing a Tree".into(),
            acting_tip: "Act super short on tiptoes trying to see over a crowd, then climb up a tree!".into(),
            options: vec!["🌳 Zacchaeus Climbing a Tree".into(), "🦁 Daniel in the Lions' Den".into(), "🎣 Peter Catching Fish".into(), "🌈 Joseph's Colorful Coat".into()],
            correct_index: 0,
        },
        CharadePrompt {
            category: "🇰🇪 Kenyan Life".into(),
            secret_title: "🏃 Eliud Kipchoge Winning a Marathon".into(),
            acting_tip: "Run in place with big strides, break a finish-line tape, and celebrate!".into(),
            options: vec!["🍳 Cooking Chapati".into(), "🚌 Riding a Matatu".into(), "🏃 Eliud Kipchoge Winning a Marathon".into(), "📷 Safari Photographer".into()],
            correct_index: 2,
        },
        CharadePrompt {
            category: "✝️ Bible Action".into(),
            secret_title: "🐋 Jonah & the Big Fish".into(),
            acting_tip: "Pretend to swim in big waves, get gulped by a giant fish, and pray inside its belly!".into(),
            options: vec!["🌊 Moses Parting the Red Sea".into(), "🐋 Jonah & the Big Fish".into(), "⭐ Wise Men Following a Star".into(), "🐑 Shepherd Counting Sheep".into()],
            correct_index: 1,
        },
    ]
}

fn build_draw_prompts() -> Vec<DrawPrompt> {
    vec![
        DrawPrompt {
            category: "✝️ Bible Sketch".into(),
            secret_word: "🚢 Noah's Ark & Rainbow".into(),
            options: vec!["🚢 Noah's Ark & Rainbow".into(), "🏰 Walls of Jericho".into(), "🐟 Five Loaves & Two Fish".into(), "⭐ Star of Bethlehem".into()],
            correct_index: 0,
        },
        DrawPrompt {
            category: "🦁 Safari Sketch".into(),
            secret_word: "🦒 A Tall Giraffe".into(),
            options: vec!["🐘 An Elephant".into(), "🦒 A Tall Giraffe".into(), "🦓 A Zebra".into(), "🐊 A Crocodile".into()],
            correct_index: 1,
        },
        DrawPrompt {
            category: "🇰🇪 Kenyan Sketch".into(),
            secret_word: "🏔️ Mount Kenya".into(),
            options: vec!["🏖️ Mombasa Beach".into(), "🚌 A Matatu".into(), "🏔️ Mount Kenya".into(), "🌳 Acacia Tree".into()],
            correct_index: 2,
        },
        DrawPrompt {
            category: "🍩 Yummy Food".into(),
            secret_word: "🍕 A Slice of Pizza".into(),
            options: vec!["🍦 Ice Cream Cone".into(), "🎂 Birthday Cake".into(), "🍌 A Banana".into(), "🍕 A Slice of Pizza".into()],
            correct_index: 3,
        },
        DrawPrompt {
            category: "✝️ Bible Sketch".into(),
            secret_word: "🐋 Jonah's Big Fish".into(),
            options: vec!["🐋 Jonah's Big Fish".into(), "🦁 Daniel's Lion".into(), "🐑 Lost Sheep".into(), "🕊️ Noah's Dove".into()],
            correct_index: 0,
        },
        DrawPrompt {
            category: "🚀 Fun Things".into(),
            secret_word: "🚀 A Space Rocket".into(),
            options: vec!["🚲 A Bicycle".into(), "🚀 A Space Rocket".into(), "⛵ A Sailboat".into(), "🚁 A Helicopter".into()],
            correct_index: 1,
        },
        DrawPrompt {
            category: "🦁 Safari Sketch".into(),
            secret_word: "🐘 An Elephant".into(),
            options: vec!["🦛 A Hippo".into(), "🦏 A Rhino".into(), "🐘 An Elephant".into(), "🦩 A Flamingo".into()],
            correct_index: 2,
        },
        DrawPrompt {
            category: "🏠 Home & Family".into(),
            secret_word: "🎂 A Birthday Cake".into(),
            options: vec!["🎂 A Birthday Cake".into(), "⏰ An Alarm Clock".into(), "🎁 A Gift Box".into(), "🏠 Our House".into()],
            correct_index: 0,
        },
    ]
}

fn build_impostor_rounds() -> Vec<ImpostorRound> {
    vec![
        ImpostorRound {
            category: "🦁 Safari Animals".into(),
            secret_word: "🐘 Elephant".into(),
            hint: "Think about its size, color, nose, or where it lives!".into(),
        },
        ImpostorRound {
            category: "✝️ Bible Stories".into(),
            secret_word: "🚢 Noah's Ark".into(),
            hint: "Think about water, animals, wood, or what appeared in the sky!".into(),
        },
        ImpostorRound {
            category: "🍩 Yummy Kenyan Food".into(),
            secret_word: "🥞 Chapati".into(),
            hint: "Think about its shape, how it's cooked, or what you eat it with!".into(),
        },
        ImpostorRound {
            category: "🇰🇪 Places in Kenya".into(),
            secret_word: "🏖️ Mombasa Beach".into(),
            hint: "Think about the weather, water, sand, or how you travel there!".into(),
        },
        ImpostorRound {
            category: "🦁 Safari Animals".into(),
            secret_word: "🦒 Giraffe".into(),
            hint: "Think about its height, spots, or what it eats!".into(),
        },
        ImpostorRound {
            category: "✝️ Bible Heroes".into(),
            secret_word: "🦁 Daniel & the Lions".into(),
            hint: "Think about prayer, bravery, or the animals in the cave!".into(),
        },
        ImpostorRound {
            category: "🏠 Around the House".into(),
            secret_word: "🛏️ Bed / Pillow".into(),
            hint: "Think about bedtime, softness, or dreams!".into(),
        },
        ImpostorRound {
            category: "🍎 Sweet Treats".into(),
            secret_word: "🍦 Ice Cream".into(),
            hint: "Think about temperature, flavors, or cones!".into(),
        },
    ]
}

fn build_wavelength_rounds() -> Vec<WavelengthRound> {
    vec![
        WavelengthRound {
            category: "🌡️ Temperature".into(),
            left_label: "🥶 Freezing Cold".into(),
            right_label: "🔥 Super Hot".into(),
            target: 78,
        },
        WavelengthRound {
            category: "📏 Size Check".into(),
            left_label: "🐜 Tiny Ant".into(),
            right_label: "🦕 Giant Dinosaur".into(),
            target: 32,
        },
        WavelengthRound {
            category: "🐆 Speed Meter".into(),
            left_label: "🐢 Slow Snail".into(),
            right_label: "🚀 Super Fast Rocket".into(),
            target: 65,
        },
        WavelengthRound {
            category: "😋 Yummy Scale".into(),
            left_label: "🥦 Plain Broccoli".into(),
            right_label: "🎂 Birthday Cake".into(),
            target: 85,
        },
        WavelengthRound {
            category: "🔊 Volume Level".into(),
            left_label: "🤫 Quiet Whisper".into(),
            right_label: "🦁 Loud Lion Roar".into(),
            target: 20,
        },
        WavelengthRound {
            category: "🪶 Weight Check".into(),
            left_label: "🪶 Light Feather".into(),
            right_label: "🐘 Heavy Elephant".into(),
            target: 50,
        },
        WavelengthRound {
            category: "⏰ Time of Day".into(),
            left_label: "🌅 Early Morning".into(),
            right_label: "🌙 Late Bedtime".into(),
            target: 42,
        },
        WavelengthRound {
            category: "🦁 Scary vs Cute".into(),
            left_label: "🐰 Fluffy Bunny".into(),
            right_label: "🐊 Big Crocodile".into(),
            target: 72,
        },
    ]
}

fn build_emoji_prompts() -> Vec<EmojiPrompt> {
    vec![
        EmojiPrompt {
            category: "😂 Silly Dinner".into(),
            prompt: "What did Anna secretly feed the dog under the dinner table?".into(),
        },
        EmojiPrompt {
            category: "🦁 Safari Surprise".into(),
            prompt: "What happened when a giraffe poked its head through our living room window?".into(),
        },
        EmojiPrompt {
            category: "✝️ Bible Adventure".into(),
            prompt: "What was the funniest animal pair boarding Noah's Ark?".into(),
        },
        EmojiPrompt {
            category: "🚗 Family Roadtrip".into(),
            prompt: "What is Dad's secret superpower when stuck in Nairobi traffic?".into(),
        },
        EmojiPrompt {
            category: "🍳 Kitchen Chaos".into(),
            prompt: "What happens when Joshua and Anna try to cook breakfast for Mom?".into(),
        },
        EmojiPrompt {
            category: "🌙 Bedtime Excuse".into(),
            prompt: "What is Joshua's #1 excuse for staying awake past bedtime?".into(),
        },
        EmojiPrompt {
            category: "🏖️ Holiday Dream".into(),
            prompt: "Describe the Wanjira family's dream weekend in 3 emojis!".into(),
        },
        EmojiPrompt {
            category: "🎁 Mystery Box".into(),
            prompt: "What is inside the giant mystery gift box in the living room?".into(),
        },
    ]
}

#[tokio::main]
async fn main() {
    let (tx, _rx) = broadcast::channel(256);
    let questions = build_family_questions();
    let charades = build_charade_prompts();
    let draws = build_draw_prompts();
    let impostors = build_impostor_rounds();
    let wavelengths = build_wavelength_rounds();
    let emojis = build_emoji_prompts();
    let total_questions = questions.len();

    let app_state = Arc::new(AppState {
        game: Mutex::new(GameState {
            mode: "QUIZ".into(),
            phase: "LOBBY".into(),
            players: HashMap::new(),
            player_order: Vec::new(),
            active_player: None,
            impostor_clue_index: 0,
            current_question: None,
            current_charade: None,
            current_draw: None,
            current_impostor: None,
            current_wavelength: None,
            current_emoji_prompt: None,
            emoji_submissions: Vec::new(),
            question_index: 0,
            total_questions,
        }),
        tx,
        questions,
        charades,
        draws,
        impostors,
        wavelengths,
        emojis,
    });

    let app = Router::new()
        .route("/", get(serve_ui))
        .route("/ws", get(ws_handler))
        .with_state(app_state);

    let port = 3030;
    let listener = tokio::net::TcpListener::bind(format!("0.0.0.0:{port}"))
        .await
        .unwrap();
    let ip = get_local_ip();
    let join_url = format!("http://{ip}:{port}");

    println!("🎉 Wanjira Family Party (6-in-1 Arcade) is LIVE!");
    println!("📺 Host TV URL:    http://localhost:{port}");
    println!("📱 Phone Join URL: {join_url}\n");

    if let Err(err) = qr2term::print_qr(&join_url) {
        eprintln!("(Could not render terminal QR code: {err})");
    }

    axum::serve(listener, app).await.unwrap();
}

async fn serve_ui() -> Html<&'static str> {
    Html(include_str!("index.html"))
}

async fn ws_handler(ws: WebSocketUpgrade, State(state): State<Arc<AppState>>) -> impl IntoResponse {
    ws.on_upgrade(|socket| handle_socket(socket, state))
}

fn mode_len(state: &AppState, mode: &str) -> usize {
    match mode {
        "CHARADES" => state.charades.len(),
        "DRAW" => state.draws.len(),
        "IMPOSTOR" => state.impostors.len(),
        "WAVELENGTH" => state.wavelengths.len(),
        "EMOJI" => state.emojis.len(),
        _ => state.questions.len(),
    }
}

fn load_round(game: &mut GameState, state: &AppState, idx: usize) {
    game.question_index = idx;
    game.phase = "PLAYING".into();
    game.current_question = None;
    game.current_charade = None;
    game.current_draw = None;
    game.current_impostor = None;
    game.current_wavelength = None;
    game.current_emoji_prompt = None;
    game.emoji_submissions.clear();

    for p in game.players.values_mut() {
        p.last_choice = None;
        p.last_slider = None;
        p.last_story = None;
        p.last_correct = None;
        p.last_points_earned = 0;
    }

    game.total_questions = mode_len(state, &game.mode);
    let rotating_player = if !game.player_order.is_empty() {
        // Offset prime step in IMPOSTOR so it's less predictable
        let step = if game.mode == "IMPOSTOR" { idx * 3 + 1 } else { idx };
        Some(game.player_order[step % game.player_order.len()].clone())
    } else {
        None
    };

    match game.mode.as_str() {
        "CHARADES" => {
            game.active_player = rotating_player;
            game.current_charade = Some(state.charades[idx].clone());
        }
        "DRAW" => {
            game.active_player = rotating_player;
            game.current_draw = Some(state.draws[idx].clone());
        }
        "IMPOSTOR" => {
            game.active_player = rotating_player;
            game.current_impostor = Some(state.impostors[idx].clone());
        }
        "WAVELENGTH" => {
            game.active_player = rotating_player;
            game.current_wavelength = Some(state.wavelengths[idx].clone());
        }
        "EMOJI" => {
            game.active_player = None;
            game.current_emoji_prompt = Some(state.emojis[idx].clone());
        }
        _ => {
            game.active_player = None;
            game.current_question = Some(state.questions[idx].clone());
        }
    }
}

fn score_round(game: &mut GameState) {
    if game.phase == "REVEAL" {
        return;
    }

    match game.mode.as_str() {
        "QUIZ" => {
            let correct_idx = game.current_question.as_ref().map(|q| q.correct_index).unwrap_or(99);
            for p in game.players.values_mut() {
                if p.last_choice == Some(correct_idx) {
                    p.streak += 1;
                    let pts = if p.streak >= 2 { 125 } else { 100 };
                    p.score += pts;
                    p.last_points_earned = pts;
                    p.last_correct = Some(true);
                } else {
                    p.streak = 0;
                    p.last_correct = Some(false);
                }
            }
        }
        "CHARADES" | "DRAW" => {
            let correct_idx = if game.mode == "CHARADES" {
                game.current_charade.as_ref().map(|c| c.correct_index).unwrap_or(99)
            } else {
                game.current_draw.as_ref().map(|d| d.correct_index).unwrap_or(99)
            };
            let actor = game.active_player.clone().unwrap_or_default();
            let mut right_count = 0u32;

            for p in game.players.values_mut() {
                if p.name == actor {
                    continue;
                }
                if p.last_choice == Some(correct_idx) {
                    p.streak += 1;
                    let pts = if p.streak >= 2 { 125 } else { 100 };
                    p.score += pts;
                    p.last_points_earned = pts;
                    p.last_correct = Some(true);
                    right_count += 1;
                } else {
                    p.streak = 0;
                    p.last_correct = Some(false);
                }
            }
            if let Some(lead) = game.players.get_mut(&actor) {
                if right_count > 0 {
                    let pts = right_count * 50;
                    lead.score += pts;
                    lead.last_points_earned = pts;
                    lead.last_correct = Some(true);
                } else {
                    lead.last_correct = Some(false);
                }
            }
        }
        "IMPOSTOR" => {
            let impostor = game.active_player.clone().unwrap_or_default();
            let impostor_idx = game.player_order.iter().position(|n| n == &impostor).unwrap_or(99);
            let mut caught_count = 0u32;

            for p in game.players.values_mut() {
                if p.name == impostor {
                    continue;
                }
                if p.last_choice == Some(impostor_idx) {
                    p.streak += 1;
                    p.score += 100;
                    p.last_points_earned = 100;
                    p.last_correct = Some(true);
                    caught_count += 1;
                } else {
                    p.streak = 0;
                    p.last_correct = Some(false);
                }
            }
            if let Some(imp) = game.players.get_mut(&impostor) {
                if caught_count == 0 {
                    imp.score += 150;
                    imp.last_points_earned = 150;
                    imp.last_correct = Some(true);
                } else {
                    imp.last_correct = Some(false);
                }
            }
        }
        "WAVELENGTH" => {
            let target = game.current_wavelength.as_ref().map(|w| w.target).unwrap_or(50);
            let clue_giver = game.active_player.clone().unwrap_or_default();
            let mut close_guessers = 0u32;

            for p in game.players.values_mut() {
                if p.name == clue_giver {
                    continue;
                }
                if let Some(val) = p.last_slider {
                    let diff = (val - target).abs();
                    let pts = if diff <= 6 {
                        150 // Bullseye!
                    } else if diff <= 15 {
                        100 // Very close!
                    } else if diff <= 25 {
                        50  // Close!
                    } else {
                        0
                    };
                    if pts > 0 {
                        p.score += pts;
                        p.last_points_earned = pts;
                        p.last_correct = Some(true);
                        if pts >= 100 {
                            close_guessers += 1;
                        }
                    } else {
                        p.last_correct = Some(false);
                    }
                }
            }
            if let Some(cg) = game.players.get_mut(&clue_giver) {
                if close_guessers > 0 {
                    let pts = close_guessers * 50;
                    cg.score += pts;
                    cg.last_points_earned = pts;
                    cg.last_correct = Some(true);
                } else {
                    cg.last_correct = Some(false);
                }
            }
        }
        "EMOJI" => {
            for p in game.players.values_mut() {
                if let Some(vote_idx) = p.last_choice {
                    if let Some(sub) = game.emoji_submissions.get_mut(vote_idx) {
                        sub.votes += 1;
                    }
                }
            }
            for sub in &game.emoji_submissions {
                if sub.votes > 0 {
                    if let Some(author) = game.players.get_mut(&sub.author) {
                        let pts = sub.votes * 100;
                        author.score += pts;
                        author.last_points_earned = pts;
                        author.last_correct = Some(true);
                    }
                }
            }
        }
        _ => {}
    }

    game.phase = "REVEAL".into();
}

async fn handle_socket(mut socket: WebSocket, state: Arc<AppState>) {
    let mut rx = state.tx.subscribe();

    let initial_state = {
        let game = state.game.lock().unwrap();
        serde_json::to_string(&*game).unwrap()
    };
    let _ = socket.send(Message::Text(initial_state.into())).await;

    loop {
        tokio::select! {
            Ok(msg) = rx.recv() => {
                if socket.send(Message::Text(msg.into())).await.is_err() {
                    break;
                }
            }
            Some(Ok(Message::Text(text))) = socket.recv() => {
                if let Ok(action) = serde_json::from_str::<ClientMsg>(&text) {
                    // Fast-path live drawing strokes directly to all screens without locking GameState
                    if matches!(action, ClientMsg::DrawStroke { .. } | ClientMsg::ClearCanvas) {
                        let _ = state.tx.send(text);
                        continue;
                    }

                    let snapshot = {
                        let mut game = state.game.lock().unwrap();
                        match action {
                            ClientMsg::Join { name } => {
                                if !game.players.contains_key(&name) {
                                    game.player_order.push(name.clone());
                                    game.players.insert(name.clone(), Player {
                                        name,
                                        score: 0,
                                        streak: 0,
                                        last_choice: None,
                                        last_slider: None,
                                        last_story: None,
                                        last_correct: None,
                                        last_points_earned: 0,
                                    });
                                }
                            }
                            ClientMsg::SetMode { mode } => {
                                game.mode = mode;
                                game.question_index = 0;
                                game.total_questions = mode_len(&state, &game.mode);
                                if game.phase != "LOBBY" && game.total_questions > 0 {
                                    load_round(&mut game, &state, 0);
                                }
                            }
                            ClientMsg::SubmitAnswer { name, choice } => {
                                if game.phase == "PLAYING" || game.phase == "VOTING" {
                                    let is_lead = matches!(game.mode.as_str(), "CHARADES" | "DRAW" | "IMPOSTOR" | "WAVELENGTH")
                                        && game.active_player.as_deref() == Some(name.as_str());
                                    if !is_lead {
                                        if let Some(p) = game.players.get_mut(&name) {
                                            p.last_choice = Some(choice);
                                        }
                                    }
                                    let all_done = !game.players.is_empty() && game.players.values().all(|p| {
                                        let p_is_lead = matches!(game.mode.as_str(), "CHARADES" | "DRAW" | "IMPOSTOR" | "WAVELENGTH")
                                            && game.active_player.as_deref() == Some(p.name.as_str());
                                        p_is_lead || p.last_choice.is_some()
                                    });
                                    if all_done {
                                        score_round(&mut game);
                                    }
                                }
                            }
                            ClientMsg::SubmitSlider { name, value } => {
                                if game.phase == "PLAYING" && game.mode == "WAVELENGTH" {
                                    let is_lead = game.active_player.as_deref() == Some(name.as_str());
                                    if !is_lead {
                                        if let Some(p) = game.players.get_mut(&name) {
                                            p.last_slider = Some(value.clamp(0, 100));
                                        }
                                    }
                                    let all_done = !game.players.is_empty() && game.players.values().all(|p| {
                                        game.active_player.as_deref() == Some(p.name.as_str()) || p.last_slider.is_some()
                                    });
                                    if all_done {
                                        score_round(&mut game);
                                    }
                                }
                            }
                            ClientMsg::SubmitEmojiStory { name, story } => {
                                if game.phase == "PLAYING" && game.mode == "EMOJI" {
                                    if let Some(p) = game.players.get_mut(&name) {
                                        p.last_story = Some(story.clone());
                                    }
                                    game.emoji_submissions.retain(|s| s.author != name);
                                    game.emoji_submissions.push(EmojiSubmission {
                                        author: name,
                                        story,
                                        votes: 0,
                                    });
                                    if !game.players.is_empty() && game.players.values().all(|p| p.last_story.is_some()) {
                                        // Move to VOTING phase and reset last_choice for voting
                                        for p in game.players.values_mut() {
                                            p.last_choice = None;
                                        }
                                        game.phase = "VOTING".into();
                                    }
                                }
                            }
                            ClientMsg::ClearAnswer { name } => {
                                if game.phase == "PLAYING" || game.phase == "VOTING" {
                                    if let Some(p) = game.players.get_mut(&name) {
                                        p.last_choice = None;
                                        p.last_slider = None;
                                        if game.phase == "PLAYING" && game.mode == "EMOJI" {
                                            p.last_story = None;
                                            game.emoji_submissions.retain(|s| s.author != name);
                                        }
                                    }
                                }
                            }
                            ClientMsg::NextQuestion => {
                                let max_len = mode_len(&state, &game.mode);
                                if game.phase == "LOBBY" {
                                    if max_len > 0 {
                                        load_round(&mut game, &state, 0);
                                    }
                                } else if game.question_index + 1 < max_len {
                                    let next_idx = game.question_index + 1;
                                    load_round(&mut game, &state, next_idx);
                                } else {
                                    game.phase = "SCOREBOARD".into();
                                }
                            }
                            ClientMsg::PrevQuestion => {
                                if game.question_index > 0 {
                                    let prev_idx = game.question_index - 1;
                                    load_round(&mut game, &state, prev_idx);
                                } else {
                                    game.phase = "LOBBY".into();
                                }
                            }
                            ClientMsg::ForceReveal => {
                                if game.phase == "PLAYING" && game.mode == "EMOJI" && !game.emoji_submissions.is_empty() {
                                    for p in game.players.values_mut() {
                                        p.last_choice = None;
                                    }
                                    game.phase = "VOTING".into();
                                } else if game.phase == "PLAYING" || game.phase == "VOTING" {
                                    score_round(&mut game);
                                }
                            }
                            ClientMsg::ShowScoreboard => {
                                game.phase = "SCOREBOARD".into();
                            }
                            ClientMsg::ResetGame => {
                                game.phase = "LOBBY".into();
                                game.question_index = 0;
                                game.active_player = None;
                                game.emoji_submissions.clear();
                                for p in game.players.values_mut() {
                                    p.score = 0;
                                    p.streak = 0;
                                    p.last_choice = None;
                                    p.last_slider = None;
                                    p.last_story = None;
                                    p.last_correct = None;
                                    p.last_points_earned = 0;
                                }
                            }
                            ClientMsg::DrawStroke { .. } | ClientMsg::ClearCanvas => {}
                        }
                        serde_json::to_string(&*game).unwrap()
                    };
                    let _ = state.tx.send(snapshot);
                }
            }
            else => break,
        }
    }
}
