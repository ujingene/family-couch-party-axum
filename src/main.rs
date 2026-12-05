use axum::{
    Router,
    extract::{
        State,
        ws::{Message, WebSocket, WebSocketUpgrade},
    },
    response::{Html, IntoResponse},
    routing::get,
};
use serde::{Deserialize, Serialize};
use std::{
    collections::HashMap,
    eprintln,
    net::UdpSocket,
    sync::{Arc, Mutex},
};
use tokio::sync::broadcast;

#[derive(Clone, Serialize, Deserialize, Debug)]
#[serde(tag = "type")]
enum ClientMsg {
    Join { name: String },
    SetMode { mode: String }, // "QUIZ" | "CHARADES"
    SubmitAnswer { name: String, choice: usize },
    ClearAnswer { name: String },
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
    last_correct: Option<bool>,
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
struct GameState {
    mode: String,  // "QUIZ" | "CHARADES"
    phase: String, // "LOBBY" | "PLAYING" | "REVEAL" | "SCOREBOARD"
    players: HashMap<String, Player>,
    player_order: Vec<String>,
    current_question: Option<Question>,
    current_charade: Option<CharadePrompt>,
    actor_name: Option<String>,
    question_index: usize,
    total_questions: usize,
}

struct AppState {
    game: Mutex<GameState>,
    tx: broadcast::Sender<String>,
    questions: Vec<Question>,
    charades: Vec<CharadePrompt>,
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
        // --- ✝️ BIBLE HEROES & STORIES (9 Questions) ---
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

        // --- 🇰🇪 KENYAN WILDLIFE, GEOGRAPHY & HISTORY (9 Questions) ---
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

        // --- 👨‍👩‍👧‍👦 FAMILY FAVORITES & KID RIDDLES (7 Questions) ---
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

#[tokio::main]
async fn main() {
    let (tx, _rx) = broadcast::channel(100);
    let questions = build_family_questions();
    let charades = build_charade_prompts();
    let total_questions = questions.len();

    let app_state = Arc::new(AppState {
        game: Mutex::new(GameState {
            mode: "QUIZ".into(),
            phase: "LOBBY".into(),
            players: HashMap::new(),
            player_order: Vec::new(),
            current_question: None,
            current_charade: None,
            actor_name: None,
            question_index: 0,
            total_questions,
        }),
        tx,
        questions,
        charades,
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
    let join_url = format!("https://{ip}:{port}");

    println!("🎉 Wanjira Family Party is LIVE!");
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

fn load_round(game: &mut GameState, state: &AppState, idx: usize) {
    game.question_index = idx;
    game.phase = "PLAYING".into();
    for p in game.players.values_mut() {
        p.last_choice = None;
        p.last_correct = None;
    }

    if game.mode == "CHARADES" {
        game.total_questions = state.charades.len();
        game.current_question = None;
        game.current_charade = Some(state.charades[idx].clone());
        if !game.player_order.is_empty() {
            let actor_idx = idx % game.player_order.len();
            game.actor_name = Some(game.player_order[actor_idx].clone());
        } else {
            game.actor_name = None;
        }
    } else {
        game.total_questions = state.questions.len();
        game.current_charade = None;
        game.actor_name = None;
        game.current_question = Some(state.questions[idx].clone());
    }
}

fn score_round(game: &mut GameState) {
    if game.phase == "REVEAL" {
        return;
    }

    if game.mode == "CHARADES" {
        let correct_idx = game
            .current_charade
            .as_ref()
            .map(|c| c.correct_index)
            .unwrap_or(99);
        let actor = game.actor_name.clone().unwrap_or_default();
        let mut correct_guessers = 0u32;

        for p in game.players.values_mut() {
            if p.name == actor {
                continue;
            }
            if let Some(choice) = p.last_choice {
                if choice == correct_idx {
                    p.streak += 1;
                    let bonus = if p.streak >= 2 { 25 } else { 0 };
                    p.score += 100 + bonus;
                    p.last_correct = Some(true);
                    correct_guessers += 1;
                } else {
                    p.streak = 0;
                    p.last_correct = Some(false);
                }
            } else {
                p.streak = 0;
                p.last_correct = Some(false);
            }
        }

        // Reward the Actor +50 pts for each family member who guessed right!
        if let Some(actor_player) = game.players.get_mut(&actor) {
            if correct_guessers > 0 {
                actor_player.score += correct_guessers * 50;
                actor_player.last_correct = Some(true);
            } else {
                actor_player.last_correct = Some(false);
            }
        }
    } else {
        let correct_idx = game
            .current_question
            .as_ref()
            .map(|q| q.correct_index)
            .unwrap_or(99);

        for p in game.players.values_mut() {
            if let Some(choice) = p.last_choice {
                if choice == correct_idx {
                    p.streak += 1;
                    let bonus = if p.streak >= 2 { 25 } else { 0 };
                    p.score += 100 + bonus;
                    p.last_correct = Some(true);
                } else {
                    p.streak = 0;
                    p.last_correct = Some(false);
                }
            } else {
                p.streak = 0;
                p.last_correct = Some(false);
            }
        }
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
                                        last_correct: None,
                                    });
                                }
                            }
                            ClientMsg::SetMode { mode } => {
                                game.mode = mode;
                                game.question_index = 0;
                                game.total_questions = if game.mode == "CHARADES" {
                                    state.charades.len()
                                } else {
                                    state.questions.len()
                                };
                                if game.phase != "LOBBY" && game.total_questions > 0 {
                                    load_round(&mut game, &state, 0);
                                }
                            }
                            ClientMsg::SubmitAnswer { name, choice } => {
                                if game.phase == "PLAYING" {
                                    let is_actor = game.mode == "CHARADES"
                                        && game.actor_name.as_deref() == Some(name.as_str());
                                    if !is_actor {
                                        if let Some(player) = game.players.get_mut(&name) {
                                            player.last_choice = Some(choice);
                                        }
                                    }

                                    // Auto-reveal once all guessing players have locked in
                                    let all_guessers_done = game.players.values().all(|p| {
                                        let p_is_actor = game.mode == "CHARADES"
                                            && game.actor_name.as_deref() == Some(p.name.as_str());
                                        p_is_actor || p.last_choice.is_some()
                                    });

                                    if !game.players.is_empty() && all_guessers_done {
                                        score_round(&mut game);
                                    }
                                }
                            }
                            ClientMsg::ClearAnswer { name } => {
                                if game.phase == "PLAYING" {
                                    if let Some(player) = game.players.get_mut(&name) {
                                        player.last_choice = None;
                                    }
                                }
                            }
                            ClientMsg::NextQuestion => {
                                let max_len = if game.mode == "CHARADES" {
                                    state.charades.len()
                                } else {
                                    state.questions.len()
                                };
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
                                if game.phase == "PLAYING" {
                                    score_round(&mut game);
                                }
                            }
                            ClientMsg::ShowScoreboard => {
                                game.phase = "SCOREBOARD".into();
                            }
                            ClientMsg::ResetGame => {
                                game.phase = "LOBBY".into();
                                game.question_index = 0;
                                game.current_question = None;
                                game.current_charade = None;
                                game.actor_name = None;
                                for p in game.players.values_mut() {
                                    p.score = 0;
                                    p.streak = 0;
                                    p.last_choice = None;
                                    p.last_correct = None;
                                }
                            }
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
