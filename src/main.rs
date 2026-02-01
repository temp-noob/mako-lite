use std::collections::HashMap;
use std::sync::Arc;
use std::time::{Duration, Instant};
use tokio::sync::Mutex;
use tokio::time::sleep;
use uuid::Uuid;

// ============================================================================
// Data Structures
// ============================================================================

#[derive(Debug, Clone, PartialEq)]
pub enum TxStatus {
    Pending,
    Speculative,
    Committed,
    Aborted,
}

#[derive(Debug, Clone)]
pub struct Transaction {
    pub id: String,
    pub key: String,
    pub amount: i32,
    pub status: TxStatus,
}

pub struct Node {
    pub id: usize,
    pub state: Arc<Mutex<HashMap<String, i32>>>,
    pub log: Arc<Mutex<Vec<Transaction>>>,
}

impl Node {
    pub fn new(id: usize) -> Self {
        Node {
            id,
            state: Arc::new(Mutex::new(HashMap::new())),
            log: Arc::new(Mutex::new(Vec::new())),
        }
    }

    pub fn with_initial_balance(id: usize, key: &str, balance: i32) -> Self {
        let mut state = HashMap::new();
        state.insert(key.to_string(), balance);
        Node {
            id,
            state: Arc::new(Mutex::new(state)),
            log: Arc::new(Mutex::new(Vec::new())),
        }
    }
}

// ============================================================================
// Network Simulator
// ============================================================================

const NETWORK_LATENCY_MS: u64 = 100;

async fn replicate_with_delay(tx: Transaction) -> Result<(), String> {
    // Simulate network latency to followers (100ms)
    sleep(Duration::from_millis(NETWORK_LATENCY_MS)).await;

    // In a real system, this would send to Node B and Node C
    // For simulation, we just acknowledge successful replication
    let _ = tx; // Use tx to avoid warning
    Ok(())
}

// ============================================================================
// Phase 1: Standard Two-Phase Commit (2PC)
// ============================================================================

async fn standard_2pc(
    node: Arc<Node>,
    key: String,
    amount: i32,
) -> Result<Transaction, String> {
    let tx_id = Uuid::new_v4().to_string();

    // Step 1: Acquire Lock
    let mut state = node.state.lock().await;

    // Check balance before decrement
    let current_balance = *state.get(&key).unwrap_or(&0);
    if current_balance < amount {
        return Err(format!("Insufficient balance: {} < {}", current_balance, amount));
    }

    let mut tx = Transaction {
        id: tx_id,
        key: key.clone(),
        amount,
        status: TxStatus::Pending,
    };

    // Step 2: Prepare/Wait - LOCK IS HELD during replication delay
    // This is the key bottleneck in standard 2PC
    replicate_with_delay(tx.clone()).await?;

    // Step 3: Update - decrement the balance
    let new_balance = current_balance - amount;
    state.insert(key, new_balance);

    // Update transaction status
    tx.status = TxStatus::Committed;

    // Log the transaction
    node.log.lock().await.push(tx.clone());

    // Step 4: Release Lock (implicit drop at end of scope)
    // Step 5: Return success
    Ok(tx)
}

// ============================================================================
// Phase 2: Speculative Decoupled Transactions (Mako)
// ============================================================================

async fn speculative_execute(
    node: Arc<Node>,
    key: String,
    amount: i32,
) -> Result<Transaction, String> {
    let tx_id = Uuid::new_v4().to_string();

    // Step 1: Acquire Lock
    let mut state = node.state.lock().await;

    // Check balance before decrement
    let current_balance = *state.get(&key).unwrap_or(&0);
    if current_balance < amount {
        return Err(format!("Insufficient balance: {} < {}", current_balance, amount));
    }

    // Step 2: Update - decrement the balance IMMEDIATELY
    let new_balance = current_balance - amount;
    state.insert(key.clone(), new_balance);

    // Create transaction with Speculative status
    let tx = Transaction {
        id: tx_id,
        key: key.clone(),
        amount,
        status: TxStatus::Speculative,
    };

    // Log the speculative transaction
    node.log.lock().await.push(tx.clone());

    // Step 3: Release Lock (implicit drop here)
    drop(state);

    // Step 4: Speculative Ack - return immediately to client
    // Step 5: Async Replicate - spawn background task
    let log_clone = Arc::clone(&node.log);
    let tx_clone = tx.clone();

    tokio::spawn(async move {
        // Replicate to followers asynchronously
        if let Ok(()) = replicate_with_delay(tx_clone.clone()).await {
            // Update transaction status to Committed after successful replication
            let mut log = log_clone.lock().await;
            if let Some(logged_tx) = log.iter_mut().find(|t| t.id == tx_clone.id) {
                logged_tx.status = TxStatus::Committed;
            }
        }
    });

    // Return speculative success immediately
    Ok(tx)
}

// ============================================================================
// Benchmarks
// ============================================================================

async fn benchmark_standard_2pc(num_tasks: usize) -> Duration {
    println!("\n=== Benchmark 1: Standard 2PC Mode ===");
    println!("Spawning {} concurrent tasks...", num_tasks);

    // Create leader node with initial balance
    let initial_balance = (num_tasks * 10) as i32;
    let leader = Arc::new(Node::with_initial_balance(0, "risk_counter", initial_balance));

    let start = Instant::now();

    let mut handles = Vec::new();
    for i in 0..num_tasks {
        let node = Arc::clone(&leader);
        let handle = tokio::spawn(async move {
            let result = standard_2pc(node, "risk_counter".to_string(), 10).await;
            if let Err(e) = &result {
                eprintln!("Task {} failed: {}", i, e);
            }
            result
        });
        handles.push(handle);
    }

    // Wait for all tasks to complete
    let mut success_count = 0;
    for handle in handles {
        if let Ok(Ok(_)) = handle.await {
            success_count += 1;
        }
    }

    let elapsed = start.elapsed();

    let final_balance = *leader.state.lock().await.get("risk_counter").unwrap_or(&0);
    let committed_txs = leader.log.lock().await.len();

    println!("Completed {} successful transactions", success_count);
    println!("Final balance: {}", final_balance);
    println!("Committed transactions in log: {}", committed_txs);
    println!("Total time: {:?}", elapsed);

    elapsed
}

async fn benchmark_speculative(num_tasks: usize) -> (Duration, Duration) {
    println!("\n=== Benchmark 2: Speculative Mode (Mako) ===");
    println!("Spawning {} concurrent tasks...", num_tasks);

    // Create leader node with initial balance
    let initial_balance = (num_tasks * 10) as i32;
    let leader = Arc::new(Node::with_initial_balance(0, "risk_counter", initial_balance));

    let start = Instant::now();

    let mut handles = Vec::new();
    for i in 0..num_tasks {
        let node = Arc::clone(&leader);
        let handle = tokio::spawn(async move {
            let result = speculative_execute(node, "risk_counter".to_string(), 10).await;
            if let Err(e) = &result {
                eprintln!("Task {} failed: {}", i, e);
            }
            result
        });
        handles.push(handle);
    }

    // Wait for all tasks to complete (speculative acks)
    let mut success_count = 0;
    for handle in handles {
        if let Ok(Ok(_)) = handle.await {
            success_count += 1;
        }
    }

    let speculative_elapsed = start.elapsed();

    let final_balance = *leader.state.lock().await.get("risk_counter").unwrap_or(&0);
    {
        let log = leader.log.lock().await;
        let speculative_count = log.iter().filter(|t| t.status == TxStatus::Speculative).count();
        let committed_count = log.iter().filter(|t| t.status == TxStatus::Committed).count();

        println!("Completed {} successful transactions (speculative acks)", success_count);
        println!("Final balance: {}", final_balance);
        println!("Speculative transactions: {}", speculative_count);
        println!("Committed transactions: {}", committed_count);
        println!("Time for speculative acks: {:?}", speculative_elapsed);
    }

    // Poll until all transactions are committed
    println!("\nPolling for full commitment...");
    let poll_interval = Duration::from_millis(10);

    loop {
        let log = leader.log.lock().await;
        let committed_count = log.iter().filter(|t| t.status == TxStatus::Committed).count();
        let total_count = log.len();

        if committed_count == total_count && total_count == num_tasks {
            let commit_elapsed = start.elapsed();
            println!("All {} transactions committed!", committed_count);
            println!("Time until full commitment: {:?}", commit_elapsed);
            return (speculative_elapsed, commit_elapsed);
        }

        drop(log); // Release lock before sleeping
        sleep(poll_interval).await;
    }
}

// ============================================================================
// Main Entry Point
// ============================================================================

#[tokio::main]
async fn main() {
    println!("╔══════════════════════════════════════════════════════════════╗");
    println!("║          Mako-Lite: 2PC vs Speculative Transactions          ║");
    println!("║          Demonstrating Throughput in High-Latency Env        ║");
    println!("╚══════════════════════════════════════════════════════════════╝");

    println!("\nConfiguration:");
    println!("  - Network latency: {}ms", NETWORK_LATENCY_MS);
    println!("  - Number of concurrent tasks: 50");
    println!("  - Each task decrements balance by 10");

    const NUM_TASKS: usize = 50;

    // Run Standard 2PC benchmark
    let standard_time = benchmark_standard_2pc(NUM_TASKS).await;

    // Run Speculative Mode benchmark
    let (speculative_ack_time, speculative_commit_time) = benchmark_speculative(NUM_TASKS).await;

    // Summary
    println!("\n╔══════════════════════════════════════════════════════════════╗");
    println!("║                      RESULTS SUMMARY                         ║");
    println!("╚══════════════════════════════════════════════════════════════╝");
    println!("Standard 2PC time:          {:?}", standard_time);
    println!("Speculative ack time:       {:?}", speculative_ack_time);
    println!("Speculative commit time:    {:?}", speculative_commit_time);

    let ack_speedup = standard_time.as_secs_f64() / speculative_ack_time.as_secs_f64();
    let commit_speedup = standard_time.as_secs_f64() / speculative_commit_time.as_secs_f64();

    println!("\nSpeedup (speculative ack):    {:.2}x faster", ack_speedup);
    println!("Speedup (full commitment):    {:.2}x faster", commit_speedup);

    println!("\n[Explanation]");
    println!("- Standard 2PC holds locks during network delay (100ms per tx)");
    println!("- Speculative mode releases locks immediately and replicates async");
    println!("- Client gets speculative ack instantly, full commit after ~100ms");
    println!("- This demonstrates why decoupled transactions improve throughput");
}
